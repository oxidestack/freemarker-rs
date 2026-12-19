//! FreeMarker's `ParseException` as a template's parse error reads: `getMessage()` is
//! `Syntax error in template "<name>" in line <l>, column <c>:\n<description>`, and the description of a syntax error
//! the generated parser raises is built from the expected tokens (`getOrRenderDescription`). Token manager errors
//! (`TokenMgrError`) become parse errors as `Template` converts them (`toParseException`).

use crate::ast::Loc;
use crate::jj::*;
use crate::lexer::{Token, TokenMgrError, jquote};

/// A template that does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub description: String,
    pub template_name: Option<String>,
    pub line: i32,
    pub column: i32,
    pub end_line: i32,
    pub end_column: i32,
}

impl ParseError {
    pub(crate) fn new(description: String, loc: Loc) -> ParseError {
        ParseError {
            description,
            template_name: None,
            line: loc.begin_line,
            column: loc.begin_column,
            end_line: loc.end_line,
            end_column: loc.end_column,
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> String {
        // `_MessageUtil.formatLocation`: a negative line is in an `?eval`-ed expression.
        let template = match &self.template_name {
            _ if self.line < 0 => "?eval-ed string".to_string(),
            Some(n) => format!("template {}", jquote(n)),
            None => "nameless template".to_string(),
        };
        format!(
            "Syntax error in {template} in line {}, column {}:\n{}",
            display_line(self.line),
            self.column,
            self.description
        )
    }
}

/// `_MessageUtil.formatPosition`'s line: a line of an `?eval`-ed expression counts from 1.
pub fn display_line(line: i32) -> i32 {
    if line >= 0 { line } else { line - (crate::parser::RUNTIME_EVAL_LINE_DISPLACEMENT - 1) }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for ParseError {}

/// What a production throws: a `ParseException`, or the token manager's `TokenMgrError`.
#[derive(Debug, Clone)]
pub(crate) enum Error {
    Parse(ParseError),
    Lex(TokenMgrError),
    /// `Template.WrongEncodingException` (the declared charset); only a template read in a known charset throws it.
    WrongEncoding(String),
}

impl Error {
    /// `Template`'s handlers: `TokenMgrError.toParseException`, then `setTemplateName`.
    pub(crate) fn into_parse_error(self, template_name: Option<&str>) -> ParseError {
        let mut e = match self {
            Error::Parse(p) => p,
            Error::Lex(t) => ParseError {
                description: t.detail,
                template_name: None,
                line: t.line,
                column: t.column,
                end_line: t.end_line,
                end_column: t.end_column,
            },
            Error::WrongEncoding(_) => unreachable!("the template loader handles a wrong encoding"),
        };
        e.template_name = template_name.map(str::to_string);
        e
    }
}

const END_TAG_SYNTAX_HINT: &str = "(Note that FreeMarker end-tags must have # or @ after the / character.)";

/// `getEndTokenDescIfIsEndToken`.
fn end_token_desc(kind: i32) -> Option<&'static str> {
    let kind = u16::try_from(kind).ok()?;
    Some(match kind {
        END_FOREACH => "#foreach",
        END_LIST => "#list",
        END_SEP => "#sep",
        END_ITEMS => "#items",
        END_SWITCH => "#switch",
        END_IF => "#if",
        END_COMPRESS => "#compress",
        END_MACRO | END_FUNCTION => "#macro or #function",
        END_TRANSFORM => "#transform",
        END_ESCAPE => "#escape",
        END_NOESCAPE => "#noescape",
        END_ASSIGN | END_GLOBAL | END_LOCAL => "#assign or #local or #global",
        END_ATTEMPT => "#attempt",
        CLOSING_CURLY_BRACKET => "\"{\"",
        CLOSE_BRACKET => "\"[\"",
        CLOSE_PAREN => "\"(\"",
        UNIFIED_CALL_END => "@...",
        _ => return None,
    })
}

/// `getExpectedEndTokenDescs`: insertion-ordered and distinct (a `LinkedHashSet`).
fn expected_end_token_descs(expected: &[Vec<i32>]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for seq in expected {
        for &k in seq {
            if let Some(d) = end_token_desc(k)
                && !out.contains(&d)
            {
                out.push(d);
            }
        }
    }
    out
}

/// The `ParseException` `generateParseException` makes: its position is the unexpected token's, its description is
/// `getOrRenderDescription()`.
pub(crate) fn describe_unexpected(tokens: &[Token], current: usize, expected: &[Vec<i32>]) -> ParseError {
    let next = tokens[current].next.expect("the unexpected token was fetched");
    let unexpected = &tokens[next];
    let mut e = ParseError {
        description: String::new(),
        template_name: None,
        line: unexpected.begin_line,
        column: unexpected.begin_column,
        end_line: unexpected.end_line,
        end_column: unexpected.end_column,
    };
    if unexpected.kind == EOF {
        let descs = expected_end_token_descs(expected);
        e.description = format!(
            "Unexpected end of file reached.{}",
            if descs.is_empty() {
                String::new()
            } else {
                format!(
                    " You have an unclosed {}. Check if the FreeMarker end-tags are present, and aren't malformed. {}",
                    descs.join(" and "),
                    END_TAG_SYNTAX_HINT
                )
            }
        );
        return e;
    }
    let max_len = expected.iter().map(|s| s.len()).max().unwrap_or(0);
    let mut desc = String::from("Encountered ");
    let mut encountered_end_tag = false;
    let mut tok = Some(next);
    for i in 0..max_len {
        if i != 0 {
            desc.push(' ');
        }
        let Some(t) = tok else { break };
        let t = &tokens[t];
        if t.kind == EOF {
            desc.push_str(TOKEN_IMAGE[0]);
            break;
        }
        if i == 0 && (t.image.starts_with("</") || t.image.starts_with("[/")) {
            encountered_end_tag = true;
        }
        desc.push_str(&jquote(&t.image));
        tok = t.next;
    }
    let kind = unexpected.kind;
    let mut end_descs: Vec<&'static str> = Vec::new();
    if end_token_desc(kind as i32).is_some() || kind == ELSE || kind == ELSE_IF {
        end_descs = expected_end_token_descs(expected);
        let removed =
            if kind == ELSE || kind == ELSE_IF { end_token_desc(END_IF as i32) } else { end_token_desc(kind as i32) };
        end_descs.retain(|d| Some(*d) != removed);
    }
    if !end_descs.is_empty() {
        if kind == ELSE || kind == ELSE_IF {
            desc.push_str(", which can only be used where an #if");
            if kind == ELSE {
                desc.push_str(" or #list");
            }
            desc.push_str(" could be closed");
        }
        desc.push_str(", but at this place only ");
        desc.push_str(if end_descs.len() > 1 { "these" } else { "this" });
        desc.push_str(" can be closed: ");
        let quoted: Vec<String> =
            end_descs.iter().map(|d| if !d.starts_with('"') { jquote(d) } else { d.to_string() }).collect();
        desc.push_str(&quoted.join(", "));
        desc.push('.');
        if encountered_end_tag {
            desc.push_str(
                " This usually because of wrong nesting of FreeMarker directives, like a missed or malformed end-tag \
                 somewhere. ",
            );
            desc.push_str(END_TAG_SYNTAX_HINT);
        }
        desc.push('\n');
        desc.push_str("Was ");
    } else {
        desc.push_str(", but was ");
    }
    desc.push_str(if expected.len() == 1 { "expecting pattern:" } else { "expecting one of these patterns:" });
    desc.push('\n');
    for (i, seq) in expected.iter().enumerate() {
        if i != 0 {
            desc.push('\n');
        }
        desc.push_str("    ");
        let images: Vec<&str> = seq.iter().map(|&k| TOKEN_IMAGE[k as usize]).collect();
        desc.push_str(&images.join(" "));
    }
    e.description = desc;
    e
}
