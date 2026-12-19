//! `FMParser`: the productions of the parser JavaCC 6.1.2 generates from `FTL.jj`, transliterated from the generated
//! `FMParser.java` with their semantic actions. The JavaCC machinery is kept as generated (`jj_ntk`, `jj_la1[n] =
//! jj_gen` at the same site numbers, the `jj_2_N` look-aheads with their `jj_3*` scanners from [`crate::jj`],
//! `jj_save`/`jj_rescan_token`, `generateParseException`), so a syntax error lists the same expected tokens as
//! FreeMarker's. Tokens are fetched lazily, exactly when the generated parser fetches them, because parser actions
//! change the token manager's state (`#ftl strict_syntax`, named arguments).

use crate::ast::*;
use crate::builtins::{self, Category};
use crate::error::{Error, ParseError};
use crate::jj::*;
use crate::lexer::{
    self, InterpolationSyntax, Lexer, NamingConvention, Token, TokenMgrError, V_2_3_0, V_2_3_19, V_2_3_20, V_2_3_24,
    jquote,
};

/// `Configuration.*_TAG_SYNTAX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSyntax {
    AutoDetect,
    AngleBracket,
    SquareBracket,
}

/// The `ParserConfiguration` a template is parsed with.
#[derive(Debug, Clone)]
pub struct ParserConfig {
    pub strict_syntax: bool,
    pub whitespace_stripping: bool,
    pub tag_syntax: TagSyntax,
    pub interpolation_syntax: InterpolationSyntax,
    pub naming_convention: NamingConvention,
    /// `Version.intValue()` of `incompatible_improvements`.
    pub incompatible_improvements: u32,
    pub tab_size: i32,
    pub output_format: OutputFormat,
    pub auto_escaping_policy: AutoEscapingPolicy,
    pub recognize_standard_file_extensions: bool,
}

impl ParserConfig {
    /// Keycloak 26.5.3's: `new Configuration()` (incompatible_improvements 2.3.0 and every default), with
    /// `HTMLOutputFormat` for template names ending with `.ftl` (`DefaultFreeMarkerProvider`).
    pub fn keycloak(template_name: &str) -> ParserConfig {
        let mut cfg = ParserConfig::default();
        if template_name.to_lowercase().ends_with(".ftl") {
            cfg.output_format = OutputFormat::Html;
        }
        cfg
    }
}

impl Default for ParserConfig {
    /// `new Configuration()`'s defaults.
    fn default() -> ParserConfig {
        ParserConfig {
            strict_syntax: true,
            whitespace_stripping: true,
            tag_syntax: TagSyntax::AngleBracket,
            interpolation_syntax: InterpolationSyntax::Legacy,
            naming_convention: NamingConvention::AutoDetect,
            incompatible_improvements: V_2_3_0,
            tab_size: 8,
            output_format: OutputFormat::Undefined,
            auto_escaping_policy: AutoEscapingPolicy::EnableIfDefault,
            recognize_standard_file_extensions: false,
        }
    }
}

/// A parsed template: the root element after the post-parse cleanup, and what the parser recorded on the `Template`.
#[derive(Debug, Clone)]
pub struct Template {
    pub source_name: Option<String>,
    pub root: Element,
    /// `addMacro`: macro and function names in definition order.
    pub macros: Vec<String>,
    /// `addImport`: `(namespace, location)` of each `#import`.
    pub imports: Vec<String>,
    /// `#ftl ns_prefixes` (prefix, namespace URI), the default namespace (prefix `D`) apart.
    pub ns_prefixes: Vec<(String, String)>,
    pub default_ns: Option<String>,
    /// `#ftl attributes` (string values only; see `ElementKind`).
    pub custom_attributes: Vec<(String, Expr)>,
    /// `#ftl encoding`, as declared.
    pub declared_encoding: Option<String>,
    pub output_format: OutputFormat,
    pub auto_escaping: bool,
    /// `getActualTagSyntax()`: true for square brackets.
    pub square_bracket_tag_syntax: bool,
    pub naming_convention: NamingConvention,
    pub interpolation_syntax: InterpolationSyntax,
}

impl Template {
    /// `getCustomAttribute(name)` of an attribute the `#ftl attributes` header set: its value as `DeepUnwrap.unwrap`
    /// gives it (a number literal is a `BigDecimal`, a sequence a `List`, a hash a `Map` in key order). `Ok(None)`
    /// if the header set no such attribute; `Err` for a value that isn't made of literals (operators, built-ins),
    /// which freemarker-rs doesn't evaluate here (Keycloak reads no custom attributes).
    pub fn custom_attribute(&self, name: &str) -> Result<Option<crate::beans::JavaValue>, String> {
        let Some((_, exp)) = self.custom_attributes.iter().find(|(n, _)| n == name) else {
            return Ok(None);
        };
        deep_unwrap_literal(exp).map(Some)
    }
}

/// `DeepUnwrap.unwrap(exp.eval(null))` for a literal.
fn deep_unwrap_literal(exp: &Expr) -> Result<crate::beans::JavaValue, String> {
    use crate::beans::JavaValue;
    Ok(match &exp.kind {
        ExprKind::String { value, dynamic: None } => JavaValue::String(value.clone()),
        ExprKind::Number(s) => JavaValue::Number(crate::number::Number::BigDecimal(
            crate::number::BigDecimal::parse(s).ok_or_else(|| format!("not a number: {s}"))?,
        )),
        ExprKind::Boolean(b) => JavaValue::Boolean(*b),
        ExprKind::List(items) => JavaValue::List(items.iter().map(deep_unwrap_literal).collect::<Result<_, _>>()?),
        ExprKind::Hash(entries) => JavaValue::Map {
            entries: entries
                .iter()
                .map(|(k, v)| Ok((deep_unwrap_literal(k)?, deep_unwrap_literal(v)?)))
                .collect::<Result<_, String>>()?,
            sorted: false,
        },
        ExprKind::Parenthetical(e) => deep_unwrap_literal(e)?,
        _ => return Err(format!("not evaluated by freemarker-rs: {}", exp.canonical_form())),
    })
}

/// Why [`parse_in_encoding`] gave no template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateParseError {
    /// A `ParseException`.
    Parse(ParseError),
    /// `Template.WrongEncodingException`: `#ftl encoding` declares this charset, not the one the source was read in.
    WrongEncoding(String),
}

/// Parses `source` as the template `source_name` (`new Template(name, sourceName, reader, cfg)`).
pub fn parse(source: &str, source_name: Option<&str>, cfg: &ParserConfig) -> Result<Template, ParseError> {
    parse_in_encoding(source, source_name, cfg, None).map_err(|e| match e {
        TemplateParseError::Parse(p) => p,
        TemplateParseError::WrongEncoding(_) => unreachable!("no encoding to check against"),
    })
}

/// [`parse`] of a source read in `encoding` (`new Template(name, sourceName, reader, cfg, encoding)`): an `#ftl`
/// header declaring another charset stops the parse with [`TemplateParseError::WrongEncoding`].
pub fn parse_in_encoding(
    source: &str,
    source_name: Option<&str>,
    cfg: &ParserConfig,
    encoding: Option<&str>,
) -> Result<Template, TemplateParseError> {
    let mut lexer = Lexer::new(source, cfg.tab_size);
    lexer.incompatible_improvements = cfg.incompatible_improvements;
    let mut p = Parser::new(cfg, source_name, lexer, true);
    p.template_encoding = encoding.map(str::to_string);
    let result = p.Root();
    match result {
        Ok(root) => Ok(Template {
            source_name: source_name.map(str::to_string),
            root,
            macros: std::mem::take(&mut p.macros),
            imports: std::mem::take(&mut p.imports),
            ns_prefixes: std::mem::take(&mut p.ns_prefixes),
            default_ns: p.default_ns.take(),
            custom_attributes: std::mem::take(&mut p.custom_attributes),
            declared_encoding: p.declared_encoding.take(),
            output_format: p.template_output_format.clone(),
            auto_escaping: p.template_auto_escaping,
            square_bracket_tag_syntax: p.ts.squ_brac_tag_syntax,
            naming_convention: p.ts.naming_convention,
            interpolation_syntax: cfg.interpolation_syntax,
        }),
        Err(Error::WrongEncoding(declared)) => Err(TemplateParseError::WrongEncoding(declared)),
        Err(e) => Err(TemplateParseError::Parse(e.into_parse_error(source_name))),
    }
}

/// `TemplateObject.RUNTIME_EVAL_LINE_DISPLACEMENT`: the line `?eval` starts its expression at, so that positions in
/// it are told apart from the template's.
pub const RUNTIME_EVAL_LINE_DISPLACEMENT: i32 = -1_000_000_000;

/// `?eval`'s parse (`BuiltInsForStringsMisc.evalBI`): `(` + `source` + `)` read as one expression in the
/// `FM_EXPRESSION` lexical state, starting at line [`RUNTIME_EVAL_LINE_DISPLACEMENT`], column 1, by a parser of the
/// template `source_name` that is not a new template. What follows the expression is not read.
pub fn parse_eval_expression(source: &str, source_name: Option<&str>, cfg: &ParserConfig) -> Result<Expr, ParseError> {
    let wrapped = format!("({source})");
    let mut lexer = Lexer::new_at(&wrapped, cfg.tab_size, RUNTIME_EVAL_LINE_DISPLACEMENT, 1);
    lexer.incompatible_improvements = cfg.incompatible_improvements;
    lexer.SwitchTo(lexer::FM_EXPRESSION);
    let mut p = Parser::new(cfg, source_name, lexer, false);
    p.Expression().map_err(|e| e.into_parse_error(source_name))
}

/// How a look-ahead scan stopped other than by answering.
pub(crate) enum Stop {
    /// `LookaheadSuccess`.
    Success,
    Err(Error),
}

impl From<Error> for Stop {
    fn from(e: Error) -> Stop {
        Stop::Err(e)
    }
}

pub(crate) type Scan = Result<bool, Stop>;
type R<T> = Result<T, Error>;

#[derive(Clone)]
struct JJCalls {
    generation: i64,
    first: Option<usize>,
    arg: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IterKind {
    List,
    ForEach,
    Items,
    UserDirective,
}

#[derive(Debug, Clone)]
struct IterCtx {
    loop_var_name: Option<String>,
    loop_var2_name: Option<String>,
    kind: IterKind,
    hash_listing: bool,
}

/// An `#escape` in effect: its variable and its (already escaped) expression.
#[derive(Clone)]
struct EscapeCtx {
    variable: String,
    escaped_expr: Expr,
}

pub struct Parser<'a> {
    cfg: &'a ParserConfig,
    source_name: Option<&'a str>,
    pub(crate) ts: Lexer,
    tokens: Vec<Token>,
    token: usize,
    jj_ntk: i32,
    pub(crate) jj_scanpos: usize,
    jj_lastpos: usize,
    jj_la: i32,
    jj_gen: i64,
    jj_la1: [i64; LA1_SIZE],
    jj_2_rtns: Vec<Vec<JJCalls>>,
    jj_rescan: bool,
    jj_expentries: Vec<Vec<i32>>,
    jj_kind: i32,
    jj_lasttokens: [i32; 100],
    jj_endpos: usize,

    strip_whitespace: bool,
    strip_text: bool,
    prevent_strippings: bool,
    incompatible_improvements: u32,
    output_format: OutputFormat,
    auto_escaping_policy: AutoEscapingPolicy,
    auto_escaping: bool,
    iterator_block_contexts: Option<Vec<IterCtx>>,
    breakable_directive_nesting: i32,
    continuable_directive_nesting: i32,
    in_macro: bool,
    in_function: bool,
    require_args_special_variable: bool,
    escapes: Vec<EscapeCtx>,
    mixed_content_nesting: i32,

    macros: Vec<String>,
    imports: Vec<String>,
    ns_prefixes: Vec<(String, String)>,
    default_ns: Option<String>,
    custom_attributes: Vec<(String, Expr)>,
    declared_encoding: Option<String>,
    /// `template.getEncoding()`: the charset the source was read in (`None`: unknown, nothing is checked).
    template_encoding: Option<String>,
    template_output_format: OutputFormat,
    template_auto_escaping: bool,
}

const MAX_LA: i32 = 2147483647;

fn loc_tt(a: &Token, b: &Token) -> Loc {
    Loc { begin_line: a.begin_line, begin_column: a.begin_column, end_line: b.end_line, end_column: b.end_column }
}
fn loc_tl(a: &Token, b: Loc) -> Loc {
    Loc { begin_line: a.begin_line, begin_column: a.begin_column, end_line: b.end_line, end_column: b.end_column }
}
fn loc_lt(a: Loc, b: &Token) -> Loc {
    Loc { begin_line: a.begin_line, begin_column: a.begin_column, end_line: b.end_line, end_column: b.end_column }
}
fn loc_ll(a: Loc, b: Loc) -> Loc {
    Loc { begin_line: a.begin_line, begin_column: a.begin_column, end_line: b.end_line, end_column: b.end_column }
}

fn bx(e: Expr) -> Box<Expr> {
    Box::new(e)
}

/// `NonStringException.STRING_COERCABLE_TYPES_DESC`.
const STRING_COERCABLE_TYPES_DESC: &str =
    "string or something automatically convertible to string (number, date or boolean)";

impl<'a> Parser<'a> {
    fn new(cfg: &'a ParserConfig, source_name: Option<&'a str>, mut ts: Lexer, new_template: bool) -> Parser<'a> {
        let (auto_escaping_policy, output_format) =
            match cfg.recognize_standard_file_extensions.then(|| format_from_std_file_ext(source_name)).flatten() {
                Some(of) => (AutoEscapingPolicy::EnableIfDefault, of),
                None => (cfg.auto_escaping_policy, cfg.output_format.clone()),
            };
        ts.strict_syntax_mode = cfg.strict_syntax;
        match cfg.tag_syntax {
            TagSyntax::AutoDetect => ts.autodetect_tag_syntax = true,
            TagSyntax::AngleBracket => ts.squ_brac_tag_syntax = false,
            TagSyntax::SquareBracket => ts.squ_brac_tag_syntax = true,
        }
        ts.interpolation_syntax = cfg.interpolation_syntax;
        ts.initial_naming_convention = cfg.naming_convention;
        ts.naming_convention = cfg.naming_convention;
        let mut p = Parser {
            cfg,
            source_name,
            ts,
            tokens: vec![Token {
                kind: EOF,
                image: String::new(),
                begin_line: 0,
                begin_column: 0,
                end_line: 0,
                end_column: 0,
                next: None,
            }],
            token: 0,
            jj_ntk: -1,
            jj_scanpos: 0,
            jj_lastpos: 0,
            jj_la: 0,
            jj_gen: 0,
            jj_la1: [-1; LA1_SIZE],
            jj_2_rtns: vec![vec![JJCalls { generation: 0, first: None, arg: 0 }]; LOOKAHEADS],
            jj_rescan: false,
            jj_expentries: Vec::new(),
            jj_kind: -1,
            jj_lasttokens: [0; 100],
            jj_endpos: 0,
            strip_whitespace: cfg.whitespace_stripping,
            strip_text: false,
            prevent_strippings: false,
            incompatible_improvements: cfg.incompatible_improvements,
            output_format,
            auto_escaping_policy,
            auto_escaping: false,
            iterator_block_contexts: None,
            breakable_directive_nesting: 0,
            continuable_directive_nesting: 0,
            in_macro: false,
            in_function: false,
            require_args_special_variable: false,
            escapes: Vec::new(),
            mixed_content_nesting: 0,
            macros: Vec::new(),
            imports: Vec::new(),
            ns_prefixes: Vec::new(),
            default_ns: None,
            custom_attributes: Vec::new(),
            declared_encoding: None,
            template_encoding: None,
            template_output_format: OutputFormat::Undefined,
            template_auto_escaping: false,
        };
        p.recalculate_auto_escaping_field();
        if new_template {
            p.template_auto_escaping = p.auto_escaping;
            p.template_output_format = p.output_format.clone();
        }
        p
    }

    // ---------------------------------------------------------------------------------------------------------
    // JavaCC machinery

    fn tok(&self, i: usize) -> &Token {
        &self.tokens[i]
    }

    fn fetch(&mut self) -> Result<usize, TokenMgrError> {
        let t = self.ts.next_token()?;
        self.tokens.push(t);
        Ok(self.tokens.len() - 1)
    }

    fn next_of(&mut self, i: usize) -> R<usize> {
        match self.tokens[i].next {
            Some(n) => Ok(n),
            None => {
                let n = self.fetch().map_err(Error::Lex)?;
                self.tokens[i].next = Some(n);
                Ok(n)
            }
        }
    }

    /// `jj_ntk_f()` when `jj_ntk == -1`.
    fn ntk(&mut self) -> R<u16> {
        if self.jj_ntk == -1 {
            let n = self.next_of(self.token)?;
            self.jj_ntk = self.tokens[n].kind as i32;
        }
        Ok(self.jj_ntk as u16)
    }

    fn la1(&mut self, site: usize) {
        self.jj_la1[site] = self.jj_gen;
    }

    fn consume(&mut self, kind: u16) -> R<usize> {
        self.consume_kind(kind as i32)
    }

    fn consume_kind(&mut self, kind: i32) -> R<usize> {
        let old = self.token;
        self.token = self.next_of(old)?;
        self.jj_ntk = -1;
        if self.tokens[self.token].kind as i32 == kind {
            self.jj_gen += 1;
            return Ok(self.token);
        }
        self.token = old;
        self.jj_kind = kind;
        Err(Error::Parse(self.generate_parse_exception()))
    }

    /// `jj_consume_token(-1); throw new ParseException();`
    fn fail<T>(&mut self) -> R<T> {
        match self.consume_kind(-1) {
            Err(e) => Err(e),
            Ok(_) => unreachable!(),
        }
    }

    pub(crate) fn jj_scan_token(&mut self, kind: u16) -> Scan {
        if self.jj_scanpos == self.jj_lastpos {
            self.jj_la -= 1;
            let n = self.next_of(self.jj_scanpos)?;
            self.jj_lastpos = n;
            self.jj_scanpos = n;
        } else {
            self.jj_scanpos = self.tokens[self.jj_scanpos].next.unwrap();
        }
        if self.jj_rescan {
            let mut i = 0;
            let mut tok = Some(self.token);
            while let Some(t) = tok {
                if t == self.jj_scanpos {
                    break;
                }
                i += 1;
                tok = self.tokens[t].next;
            }
            if tok.is_some() {
                self.jj_add_error_token(kind as i32, i);
            }
        }
        if self.tokens[self.jj_scanpos].kind != kind {
            return Ok(true);
        }
        if self.jj_la == 0 && self.jj_scanpos == self.jj_lastpos {
            return Err(Stop::Success);
        }
        Ok(false)
    }

    /// `jj_2_N(xla)`.
    fn jj_2(&mut self, n: usize, xla: i32) -> R<bool> {
        self.jj_la = xla;
        self.jj_scanpos = self.token;
        self.jj_lastpos = self.token;
        let r = match self.jj_3(n) {
            Ok(b) => Ok(!b),
            Err(Stop::Success) => Ok(true),
            Err(Stop::Err(e)) => Err(e),
        };
        self.jj_save(n - 1, xla);
        r
    }

    fn jj_save(&mut self, index: usize, xla: i32) {
        let current = self.jj_gen;
        let chain = &mut self.jj_2_rtns[index];
        let mut i = 0;
        while chain[i].generation > current {
            if i + 1 == chain.len() {
                chain.push(JJCalls { generation: 0, first: None, arg: 0 });
                i += 1;
                break;
            }
            i += 1;
        }
        chain[i].generation = current + xla as i64 - self.jj_la as i64;
        chain[i].first = Some(self.token);
        chain[i].arg = xla;
    }

    fn jj_add_error_token(&mut self, kind: i32, pos: usize) {
        if pos >= 100 {
            return;
        }
        if pos == self.jj_endpos + 1 {
            self.jj_lasttokens[self.jj_endpos] = kind;
            self.jj_endpos += 1;
        } else if self.jj_endpos != 0 {
            let entry: Vec<i32> = self.jj_lasttokens[..self.jj_endpos].to_vec();
            // JavaCC 6.1.2 adds the entry only when an equal one is already there.
            if self.jj_expentries.contains(&entry) {
                self.jj_expentries.push(entry);
            }
            if pos != 0 {
                self.jj_endpos = pos;
                self.jj_lasttokens[pos - 1] = kind;
            }
        }
    }

    fn jj_rescan_token(&mut self) -> Result<(), Error> {
        self.jj_rescan = true;
        for i in 0..LOOKAHEADS {
            let mut j = 0;
            loop {
                let p = self.jj_2_rtns[i][j].clone();
                if p.generation > self.jj_gen {
                    self.jj_la = p.arg;
                    self.jj_lastpos = p.first.unwrap();
                    self.jj_scanpos = p.first.unwrap();
                    match self.jj_3(i + 1) {
                        Ok(_) | Err(Stop::Success) => {}
                        Err(Stop::Err(e)) => {
                            self.jj_rescan = false;
                            return Err(e);
                        }
                    }
                }
                j += 1;
                if j >= self.jj_2_rtns[i].len() {
                    break;
                }
            }
        }
        self.jj_rescan = false;
        Ok(())
    }

    fn generate_parse_exception(&mut self) -> ParseError {
        self.jj_expentries.clear();
        let mut la1tokens = [false; 158];
        if self.jj_kind >= 0 {
            la1tokens[self.jj_kind as usize] = true;
            self.jj_kind = -1;
        }
        for i in 0..LA1_SIZE {
            if self.jj_la1[i] == self.jj_gen {
                for j in 0..32 {
                    for (w, table) in [LA1_0, LA1_1, LA1_2, LA1_3, LA1_4].iter().enumerate() {
                        if table[i] & (1u32 << j) != 0 {
                            la1tokens[32 * w + j] = true;
                        }
                    }
                }
            }
        }
        for (i, &on) in la1tokens.iter().enumerate() {
            if on {
                self.jj_expentries.push(vec![i as i32]);
            }
        }
        self.jj_endpos = 0;
        // A token manager error while re-scanning would surface in Java; the expected list is what matters here.
        let _ = self.jj_rescan_token();
        self.jj_add_error_token(0, 0);
        let expected = std::mem::take(&mut self.jj_expentries);
        crate::error::describe_unexpected(&self.tokens, self.token, &expected)
    }

    // ---------------------------------------------------------------------------------------------------------
    // Helpers of FMParser

    fn err_tok(&self, msg: impl Into<String>, t: usize) -> Error {
        let t = self.tok(t);
        Error::Parse(ParseError::new(msg.into(), loc_tt(t, t)))
    }

    fn err_loc(&self, msg: impl Into<String>, loc: Loc) -> Error {
        Error::Parse(ParseError::new(msg.into(), loc))
    }

    fn check_naming_convention(&mut self, t: usize) -> R<()> {
        let tok = self.tokens[t].clone();
        self.ts.check_naming_convention(&tok).map_err(Error::Lex)
    }

    fn recalculate_auto_escaping_field(&mut self) {
        self.auto_escaping = if self.output_format.is_markup() {
            match self.auto_escaping_policy {
                AutoEscapingPolicy::EnableIfDefault => self.output_format.is_auto_escaped_by_default(),
                AutoEscapingPolicy::EnableIfSupported => true,
                AutoEscapingPolicy::Disable => false,
            }
        } else {
            false
        };
    }

    fn markup_output_format(&self) -> Option<OutputFormat> {
        self.output_format.is_markup().then(|| self.output_format.clone())
    }

    fn not_string_literal(&self, exp: &Expr, expected: &str) -> R<()> {
        if let ExprKind::String { .. } = exp.kind {
            return Err(
                self.err_loc(format!("Found string literal: {}. Expecting: {expected}", exp.canonical_form()), exp.loc)
            );
        }
        Ok(())
    }

    fn not_number_literal(&self, exp: &Expr, expected: &str) -> R<()> {
        if let ExprKind::Number(_) = exp.kind {
            return Err(
                self.err_loc(format!("Found number literal: {}. Expecting {expected}", exp.canonical_form()), exp.loc)
            );
        }
        Ok(())
    }

    fn not_boolean_literal(&self, exp: &Expr, expected: &str) -> R<()> {
        if let ExprKind::Boolean(_) = exp.kind {
            return Err(self.err_loc(format!("Found: {} literal. Expecting {expected}", exp.canonical_form()), exp.loc));
        }
        Ok(())
    }

    fn not_hash_literal(&self, exp: &Expr, expected: &str) -> R<()> {
        if let ExprKind::Hash(_) = exp.kind {
            return Err(
                self.err_loc(format!("Found hash literal: {}. Expecting {expected}", exp.canonical_form()), exp.loc)
            );
        }
        Ok(())
    }

    fn not_list_literal(&self, exp: &Expr, expected: &str) -> R<()> {
        if let ExprKind::List(_) = exp.kind {
            return Err(
                self.err_loc(format!("Found list literal: {}. Expecting {expected}", exp.canonical_form()), exp.loc)
            );
        }
        Ok(())
    }

    fn number_literal_only(&self, exp: &Expr) -> R<()> {
        self.not_string_literal(exp, "number")?;
        self.not_list_literal(exp, "number")?;
        self.not_hash_literal(exp, "number")?;
        self.not_boolean_literal(exp, "number")
    }

    fn string_literal_only(&self, exp: &Expr) -> R<()> {
        self.not_number_literal(exp, "string")?;
        self.not_list_literal(exp, "string")?;
        self.not_hash_literal(exp, "string")?;
        self.not_boolean_literal(exp, "string")
    }

    fn boolean_literal_only(&self, exp: &Expr) -> R<()> {
        self.not_string_literal(exp, "boolean (true/false)")?;
        self.not_list_literal(exp, "boolean (true/false)")?;
        self.not_hash_literal(exp, "boolean (true/false)")?;
        self.not_number_literal(exp, "boolean (true/false)")
    }

    fn escaped_expression(&self, exp: &Expr) -> R<Expr> {
        match self.escapes.first() {
            Some(esc) => replace_identifier(&esc.escaped_expr, &esc.variable, exp).map_err(Error::Parse),
            None => Ok(exp.clone()),
        }
    }

    /// `getBoolean(exp, legacyCompat)`.
    fn get_boolean(&self, exp: &Expr, legacy_compat: bool) -> R<bool> {
        match parse_time_eval(exp) {
            Err(cause) => {
                Err(self.err_loc(format!("{cause}\nCould not evaluate expression: {}", exp.canonical_form()), exp.loc))
            }
            Ok(ParseTimeModel::Boolean(b)) => Ok(b),
            Ok(ParseTimeModel::String(s)) if legacy_compat => match get_yes_no(&s) {
                Some(b) => Ok(b),
                None => Err(self.err_loc(
                    format!(
                        "Illegal boolean value: {}\nExpecting boolean (true/false), found: {}",
                        get_yes_no_subject(&s),
                        exp.canonical_form()
                    ),
                    exp.loc,
                )),
            },
            Ok(_) => Err(self.err_loc("Expecting boolean (true/false) parameter", exp.loc)),
        }
    }

    fn check_current_output_format_can_escape(&self, start: usize) -> R<()> {
        if !self.output_format.is_markup() {
            return Err(
                self.err_tok(format!("The current output format can't do escaping: {}", self.output_format), start)
            );
        }
        Ok(())
    }

    fn push_iterator_block_context(&mut self) -> usize {
        let ctxs = self.iterator_block_contexts.get_or_insert_with(Vec::new);
        ctxs.push(IterCtx { loop_var_name: None, loop_var2_name: None, kind: IterKind::List, hash_listing: false });
        ctxs.len() - 1
    }

    fn pop_iterator_block_context(&mut self) {
        self.iterator_block_contexts.as_mut().unwrap().pop();
    }

    fn peek_iterator_block_context(&self) -> Option<usize> {
        self.iterator_block_contexts.as_ref().and_then(|c| c.len().checked_sub(1))
    }

    fn ctx(&mut self, i: usize) -> &mut IterCtx {
        &mut self.iterator_block_contexts.as_mut().unwrap()[i]
    }

    fn check_loop_variable_built_in_lho(&self, loop_var_name: &str, lho: &Expr, bi_name: usize) -> R<()> {
        let image = &self.tok(bi_name).image;
        if let Some(ctxs) = &self.iterator_block_contexts {
            for ctx in ctxs.iter().rev() {
                if ctx.loop_var_name.as_deref() == Some(loop_var_name)
                    || ctx.loop_var2_name.as_deref() == Some(loop_var_name)
                {
                    if ctx.kind == IterKind::UserDirective {
                        return Err(self.err_loc(
                            format!(
                                "The left hand operand of ?{image} can't be the loop variable of an user defined \
                                 directive: {loop_var_name}"
                            ),
                            lho.loc,
                        ));
                    }
                    return Ok(());
                }
            }
        }
        Err(self.err_loc(
            format!(
                "The left hand operand of ?{image} must be a loop variable, but there's no loop variable in scope with \
                 this name: {loop_var_name}"
            ),
            lho.loc,
        ))
    }

    fn for_each_directive_symbol(&self) -> &'static str {
        if self.ts.naming_convention == NamingConvention::CamelCase { "#forEach" } else { "#foreach" }
    }

    fn is_expression_start(k: u16) -> bool {
        matches!(
            k,
            STRING_LITERAL
                | RAW_STRING
                | FALSE
                | TRUE
                | INTEGER
                | DECIMAL
                | DOT
                | PLUS
                | MINUS
                | EXCLAM
                | OPEN_BRACKET
                | OPEN_PAREN
                | OPENING_CURLY_BRACKET
                | ID
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // Expressions

    #[allow(non_snake_case)]
    fn Expression(&mut self) -> R<Expr> {
        self.OrExpression()
    }

    #[allow(non_snake_case)]
    fn PrimaryExpression(&mut self) -> R<Expr> {
        let mut exp = self.AtomicExpression()?;
        loop {
            match self.ntk()? {
                DOT | BUILT_IN | EXISTS | EXCLAM | OPEN_BRACKET | OPEN_PAREN | TERMINATING_EXCLAM => {}
                _ => {
                    self.la1(0);
                    break;
                }
            }
            exp = match self.ntk()? {
                DOT => self.DotVariable(exp)?,
                OPEN_BRACKET => self.DynamicKey(exp)?,
                OPEN_PAREN => self.MethodArgs(exp)?,
                BUILT_IN => self.BuiltIn(exp)?,
                EXCLAM | TERMINATING_EXCLAM => self.DefaultTo(exp)?,
                EXISTS => self.Exists(exp)?,
                _ => {
                    self.la1(1);
                    return self.fail();
                }
            };
        }
        Ok(exp)
    }

    #[allow(non_snake_case)]
    fn AtomicExpression(&mut self) -> R<Expr> {
        match self.ntk()? {
            INTEGER | DECIMAL => self.NumberLiteral(),
            OPENING_CURLY_BRACKET => self.HashLiteral(),
            STRING_LITERAL | RAW_STRING => self.StringLiteral(true),
            FALSE | TRUE => self.BooleanLiteral(),
            OPEN_BRACKET => self.ListLiteral(),
            ID => self.Identifier(),
            OPEN_PAREN => self.Parenthesis(),
            DOT => self.BuiltinVariable(),
            _ => {
                self.la1(2);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn Parenthesis(&mut self) -> R<Expr> {
        let start = self.consume(OPEN_PAREN)?;
        let exp = self.Expression()?;
        let end = self.consume(CLOSE_PAREN)?;
        Ok(Expr { kind: ExprKind::Parenthetical(bx(exp)), loc: loc_tt(self.tok(start), self.tok(end)) })
    }

    #[allow(non_snake_case)]
    fn UnaryExpression(&mut self) -> R<Expr> {
        match self.ntk()? {
            PLUS | MINUS => self.UnaryPlusMinusExpression(),
            EXCLAM => self.NotExpression(),
            STRING_LITERAL
            | RAW_STRING
            | FALSE
            | TRUE
            | INTEGER
            | DECIMAL
            | DOT
            | OPEN_BRACKET
            | OPEN_PAREN
            | OPENING_CURLY_BRACKET
            | ID => self.PrimaryExpression(),
            _ => {
                self.la1(3);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn NotExpression(&mut self) -> R<Expr> {
        let mut nots = Vec::new();
        loop {
            let t = self.consume(EXCLAM)?;
            nots.push(t);
            if self.ntk()? != EXCLAM {
                self.la1(4);
                break;
            }
        }
        let mut exp = self.PrimaryExpression()?;
        for &t in nots.iter().rev() {
            let loc = loc_tl(self.tok(t), exp.loc);
            exp = Expr { kind: ExprKind::Not(bx(exp)), loc };
        }
        Ok(exp)
    }

    #[allow(non_snake_case)]
    fn UnaryPlusMinusExpression(&mut self) -> R<Expr> {
        let (t, minus) = match self.ntk()? {
            PLUS => (self.consume(PLUS)?, false),
            MINUS => (self.consume(MINUS)?, true),
            _ => {
                self.la1(5);
                return self.fail();
            }
        };
        let exp = self.PrimaryExpression()?;
        let loc = loc_tl(self.tok(t), exp.loc);
        Ok(Expr { kind: ExprKind::UnaryPlusMinus { exp: bx(exp), minus }, loc })
    }

    #[allow(non_snake_case)]
    fn AdditiveExpression(&mut self) -> R<Expr> {
        let mut lhs = self.MultiplicativeExpression()?;
        loop {
            if !self.jj_2(1, MAX_LA)? {
                break;
            }
            let plus = match self.ntk()? {
                PLUS => {
                    self.consume(PLUS)?;
                    true
                }
                MINUS => {
                    self.consume(MINUS)?;
                    false
                }
                _ => {
                    self.la1(6);
                    return self.fail();
                }
            };
            let rhs = self.MultiplicativeExpression()?;
            let loc = loc_ll(lhs.loc, rhs.loc);
            lhs = if plus {
                Expr { kind: ExprKind::AddConcat(bx(lhs), bx(rhs)), loc }
            } else {
                self.number_literal_only(&lhs)?;
                self.number_literal_only(&rhs)?;
                Expr { kind: ExprKind::Arithmetic { lhs: bx(lhs), rhs: bx(rhs), op: ArithmeticOp::Subtraction }, loc }
            };
        }
        Ok(lhs)
    }

    #[allow(non_snake_case)]
    fn MultiplicativeExpression(&mut self) -> R<Expr> {
        let mut lhs = self.UnaryExpression()?;
        loop {
            if !self.jj_2(2, MAX_LA)? {
                break;
            }
            let op = match self.ntk()? {
                TIMES => {
                    self.consume(TIMES)?;
                    ArithmeticOp::Multiplication
                }
                DIVIDE => {
                    self.consume(DIVIDE)?;
                    ArithmeticOp::Division
                }
                PERCENT => {
                    self.consume(PERCENT)?;
                    ArithmeticOp::Modulo
                }
                _ => {
                    self.la1(7);
                    return self.fail();
                }
            };
            let rhs = self.UnaryExpression()?;
            self.number_literal_only(&lhs)?;
            self.number_literal_only(&rhs)?;
            let loc = loc_ll(lhs.loc, rhs.loc);
            lhs = Expr { kind: ExprKind::Arithmetic { lhs: bx(lhs), rhs: bx(rhs), op }, loc };
        }
        Ok(lhs)
    }

    #[allow(non_snake_case)]
    fn EqualityExpression(&mut self) -> R<Expr> {
        let lhs = self.RelationalExpression()?;
        if self.jj_2(3, MAX_LA)? {
            let t = match self.ntk()? {
                NOT_EQUALS => self.consume(NOT_EQUALS)?,
                EQUALS => self.consume(EQUALS)?,
                DOUBLE_EQUALS => self.consume(DOUBLE_EQUALS)?,
                _ => {
                    self.la1(8);
                    return self.fail();
                }
            };
            let rhs = self.RelationalExpression()?;
            let d = "different type for equality check";
            self.not_hash_literal(&lhs, d)?;
            self.not_hash_literal(&rhs, d)?;
            self.not_list_literal(&lhs, d)?;
            self.not_list_literal(&rhs, d)?;
            let loc = loc_ll(lhs.loc, rhs.loc);
            let op = self.tok(t).image.clone();
            return Ok(Expr { kind: ExprKind::Comparison { lhs: bx(lhs), rhs: bx(rhs), op }, loc });
        }
        Ok(lhs)
    }

    #[allow(non_snake_case)]
    fn RelationalExpression(&mut self) -> R<Expr> {
        let lhs = self.RangeExpression()?;
        if self.jj_2(4, MAX_LA)? {
            let t = match self.ntk()? {
                k @ (NATURAL_GTE | ESCAPED_GTE | NATURAL_GT | ESCAPED_GT | LESS_THAN_EQUALS | LESS_THAN) => {
                    self.consume(k)?
                }
                _ => {
                    self.la1(9);
                    return self.fail();
                }
            };
            let rhs = self.RangeExpression()?;
            self.number_literal_only(&lhs)?;
            self.number_literal_only(&rhs)?;
            let loc = loc_ll(lhs.loc, rhs.loc);
            let op = self.tok(t).image.clone();
            return Ok(Expr { kind: ExprKind::Comparison { lhs: bx(lhs), rhs: bx(rhs), op }, loc });
        }
        Ok(lhs)
    }

    #[allow(non_snake_case)]
    fn RangeExpression(&mut self) -> R<Expr> {
        let lhs = self.AdditiveExpression()?;
        match self.ntk()? {
            DOT_DOT | DOT_DOT_LESS | DOT_DOT_ASTERISK => {
                let mut rhs = None;
                let mut dot_dot = None;
                let end_type;
                match self.ntk()? {
                    DOT_DOT_LESS | DOT_DOT_ASTERISK => {
                        end_type = match self.ntk()? {
                            DOT_DOT_LESS => {
                                self.consume(DOT_DOT_LESS)?;
                                RangeEnd::Exclusive
                            }
                            DOT_DOT_ASTERISK => {
                                self.consume(DOT_DOT_ASTERISK)?;
                                RangeEnd::SizeLimited
                            }
                            _ => {
                                self.la1(10);
                                return self.fail();
                            }
                        };
                        rhs = Some(self.AdditiveExpression()?);
                    }
                    DOT_DOT => {
                        dot_dot = Some(self.consume(DOT_DOT)?);
                        let mut et = RangeEnd::Unbound;
                        if self.jj_2(5, MAX_LA)? {
                            rhs = Some(self.AdditiveExpression()?);
                            et = RangeEnd::Inclusive;
                        }
                        end_type = et;
                    }
                    _ => {
                        self.la1(11);
                        return self.fail();
                    }
                }
                self.number_literal_only(&lhs)?;
                if let Some(r) = &rhs {
                    self.number_literal_only(r)?;
                }
                let loc = match &rhs {
                    Some(r) => loc_ll(lhs.loc, r.loc),
                    None => loc_lt(lhs.loc, self.tok(dot_dot.unwrap())),
                };
                Ok(Expr { kind: ExprKind::Range { lhs: bx(lhs), rhs: rhs.map(bx), end: end_type }, loc })
            }
            _ => {
                self.la1(12);
                Ok(lhs)
            }
        }
    }

    #[allow(non_snake_case)]
    fn AndExpression(&mut self) -> R<Expr> {
        let mut lhs = self.EqualityExpression()?;
        while self.jj_2(6, MAX_LA)? {
            self.consume(AND)?;
            let rhs = self.EqualityExpression()?;
            self.boolean_literal_only(&lhs)?;
            self.boolean_literal_only(&rhs)?;
            let loc = loc_ll(lhs.loc, rhs.loc);
            lhs = Expr { kind: ExprKind::And(bx(lhs), bx(rhs)), loc };
        }
        Ok(lhs)
    }

    #[allow(non_snake_case)]
    fn OrExpression(&mut self) -> R<Expr> {
        let mut lhs = self.AndExpression()?;
        while self.jj_2(7, MAX_LA)? {
            self.consume(OR)?;
            let rhs = self.AndExpression()?;
            self.boolean_literal_only(&lhs)?;
            self.boolean_literal_only(&rhs)?;
            let loc = loc_ll(lhs.loc, rhs.loc);
            lhs = Expr { kind: ExprKind::Or(bx(lhs), bx(rhs)), loc };
        }
        Ok(lhs)
    }

    #[allow(non_snake_case)]
    fn ListLiteral(&mut self) -> R<Expr> {
        let begin = self.consume(OPEN_BRACKET)?;
        let values = self.PositionalArgs()?;
        let end = self.consume(CLOSE_BRACKET)?;
        Ok(Expr { kind: ExprKind::List(values), loc: loc_tt(self.tok(begin), self.tok(end)) })
    }

    #[allow(non_snake_case)]
    fn NumberLiteral(&mut self) -> R<Expr> {
        let t = match self.ntk()? {
            INTEGER => self.consume(INTEGER)?,
            DECIMAL => self.consume(DECIMAL)?,
            _ => {
                self.la1(13);
                return self.fail();
            }
        };
        let tok = self.tok(t);
        Ok(Expr { kind: ExprKind::Number(tok.image.clone()), loc: loc_tt(tok, tok) })
    }

    #[allow(non_snake_case)]
    fn Identifier(&mut self) -> R<Expr> {
        let t = self.consume(ID)?;
        let tok = self.tok(t);
        Ok(Expr { kind: ExprKind::Identifier(tok.image.clone()), loc: loc_tt(tok, tok) })
    }

    #[allow(non_snake_case)]
    fn IdentifierOrStringLiteral(&mut self) -> R<Expr> {
        match self.ntk()? {
            ID => self.Identifier(),
            STRING_LITERAL | RAW_STRING => self.StringLiteral(false),
            _ => {
                self.la1(14);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn BuiltinVariable(&mut self) -> R<Expr> {
        let dot = self.consume(DOT)?;
        let name = self.consume(ID)?;
        self.check_naming_convention(name)?;
        let name_str = self.tok(name).image.clone();
        let parse_time_value = match name_str.as_str() {
            "output_format" | "outputFormat" => Some(ParseTimeValue::String(self.output_format.name())),
            "auto_esc" | "autoEsc" => Some(ParseTimeValue::Boolean(self.auto_escaping)),
            "args" => {
                if !self.in_macro && !self.in_function {
                    return Err(self.err_tok(
                        "The \"args\" special variable must be inside a macro or function in the template source code.",
                        name,
                    ));
                }
                self.require_args_special_variable = true;
                None
            }
            _ => None,
        };
        if builtins::SPEC_VAR_NAMES.binary_search(&name_str.as_str()).is_err() {
            return Err(self.err_tok(unknown_builtin_variable_message(&name_str, self.ts.naming_convention), name));
        }
        Ok(Expr {
            kind: ExprKind::BuiltinVariable { name: name_str, parse_time_value },
            loc: loc_tt(self.tok(dot), self.tok(name)),
        })
    }

    #[allow(non_snake_case)]
    fn DefaultTo(&mut self, exp: Expr) -> R<Expr> {
        let mut rhs = None;
        let t = match self.ntk()? {
            TERMINATING_EXCLAM => self.consume(TERMINATING_EXCLAM)?,
            EXCLAM => {
                let t = self.consume(EXCLAM)?;
                if self.jj_2(8, MAX_LA)? {
                    rhs = Some(self.Expression()?);
                }
                t
            }
            _ => {
                self.la1(15);
                return self.fail();
            }
        };
        let loc = match &rhs {
            None => {
                let tk = self.tok(t);
                Loc {
                    begin_line: exp.loc.begin_line,
                    begin_column: exp.loc.begin_column,
                    end_line: tk.begin_line,
                    end_column: tk.begin_column,
                }
            }
            Some(r) => loc_ll(exp.loc, r.loc),
        };
        Ok(Expr { kind: ExprKind::DefaultTo { lhs: bx(exp), rhs: rhs.map(bx) }, loc })
    }

    #[allow(non_snake_case)]
    fn Exists(&mut self, exp: Expr) -> R<Expr> {
        let t = self.consume(EXISTS)?;
        let loc = loc_lt(exp.loc, self.tok(t));
        Ok(Expr { kind: ExprKind::Exists(bx(exp)), loc })
    }

    #[allow(non_snake_case)]
    fn BuiltIn(&mut self, lho: Expr) -> R<Expr> {
        self.consume(BUILT_IN)?;
        let t = self.consume(ID)?;
        self.check_naming_convention(t)?;
        let key = self.tok(t).image.clone();
        let Some((category, class)) = builtins::lookup(&key) else {
            return Err(self.err_tok(unknown_builtin_message(&key, self.ts.naming_convention), t));
        };
        // `BuiltIn.newBuiltIn`'s `ICIChainMember` walk: `htmlBI` itself from 2.3.20, its 2.3.0 predecessor before.
        let class = if class == "BuiltInsForStringsEncoding$htmlBI$BIBeforeICI2d3d20"
            && self.incompatible_improvements >= V_2_3_20
        {
            "BuiltInsForStringsEncoding$htmlBI"
        } else {
            class
        };
        let loc = loc_lt(lho.loc, self.tok(t));
        let mut bi = BuiltIn {
            key: key.clone(),
            target: lho,
            category,
            class,
            binding: BuiltInBinding::None,
            args: None,
            directly_called: false,
        };
        let mk = |bi: BuiltIn, loc: Loc| Expr { kind: ExprKind::BuiltIn(Box::new(bi)), loc };
        match category {
            Category::Plain => return Ok(mk(bi, loc)),
            Category::LoopVariable => {
                let ExprKind::Identifier(name) = &bi.target.kind else {
                    return Err(self.err_loc(
                        format!(
                            "Expression used as the left hand operand of ?{key} must be a simple loop variable name."
                        ),
                        bi.target.loc,
                    ));
                };
                let name = name.clone();
                self.check_loop_variable_built_in_lho(&name, &bi.target, t)?;
                bi.binding = BuiltInBinding::LoopVariable(name);
                return Ok(mk(bi, loc));
            }
            Category::BannedWhenAutoEscaping => {
                if self.output_format.is_markup() && self.auto_escaping {
                    return Err(self.err_tok(
                        format!(
                            "Using ?{key} (legacy escaping) is not allowed when auto-escaping is on with a markup \
                             output format ({}), to avoid double-escaping mistakes.",
                            self.output_format.name()
                        ),
                        t,
                    ));
                }
                return Ok(mk(bi, loc));
            }
            Category::MarkupOutputFormatBound => {
                if !self.output_format.is_markup() {
                    return Err(self.err_tok(
                        format!(
                            "?{key} can't be used here, as the current output format isn't a markup (escaping) \
                             format: {}",
                            self.output_format
                        ),
                        t,
                    ));
                }
                bi.binding = BuiltInBinding::MarkupOutputFormat(self.output_format.clone());
                return Ok(mk(bi, loc));
            }
            Category::OutputFormatBound => {
                bi.binding = BuiltInBinding::OutputFormat(self.output_format.clone(), self.auto_escaping_policy);
                return Ok(mk(bi, loc));
            }
            _ => {}
        }
        if category == Category::ParseTimeParameters {
            let open = self.consume(OPEN_PAREN)?;
            let args = self.PositionalArgs()?;
            let close = self.consume(CLOSE_PAREN)?;
            let loc = loc_lt(bi.target.loc, self.tok(close));
            self.bind_to_parameters(&mut bi, args, open, close)?;
            return Ok(mk(bi, loc));
        }
        if category == Category::ParseTimeLambdaParameters {
            let open = self.consume(OPEN_PAREN)?;
            let args = self.PositionalMaybeLambdaArgs()?;
            let close = self.consume(CLOSE_PAREN)?;
            let loc = loc_lt(bi.target.loc, self.tok(close));
            self.bind_to_parameters(&mut bi, args, open, close)?;
            return Ok(mk(bi, loc));
        }
        // BuiltInWithDirectCallOptimization
        if self.jj_2(9, MAX_LA)? {
            bi.directly_called = true;
            let exp = mk(bi, loc);
            return self.MethodArgs(exp);
        }
        Ok(mk(bi, loc))
    }

    fn bind_to_parameters(&self, bi: &mut BuiltIn, args: Vec<Expr>, open: usize, close: usize) -> R<()> {
        let count_err = |desc: &str| {
            let (o, c) = (self.tok(open), self.tok(close));
            self.err_loc(
                format!("?{}(...) {desc} parameters", bi.key),
                Loc {
                    begin_line: o.begin_line,
                    begin_column: o.begin_column,
                    end_line: c.end_line,
                    end_column: c.end_column,
                },
            )
        };
        match bi.class {
            "BuiltInsWithLazyConditionals$then_BI" => {
                if args.len() != 2 {
                    return Err(count_err("requires exactly 2"));
                }
            }
            "BuiltInsWithLazyConditionals$switch_BI" => {
                if args.len() < 2 {
                    return Err(count_err("must have at least 2"));
                }
            }
            _ => {
                // IntermediateStreamOperationLikeBuiltIn
                if args.len() != 1 {
                    return Err(count_err("requires exactly 1"));
                }
                if let ExprKind::Lambda { params, .. } = &args[0].kind
                    && params.len() != 1
                {
                    return Err(self.err_loc(
                        format!(
                            "?{}(...) parameter lambda expression must declare exactly 1 parameter, but it \
                                 declared {}.",
                            bi.key,
                            params.len()
                        ),
                        args[0].loc,
                    ));
                }
            }
        }
        bi.args = Some(args);
        Ok(())
    }

    #[allow(non_snake_case)]
    fn LocalLambdaExpression(&mut self) -> R<Expr> {
        if self.jj_2(10, MAX_LA)? {
            let (open, params, _close) = self.LambdaExpressionParameterList()?;
            self.consume(LAMBDA_ARROW)?;
            let rhs = self.OrExpression()?;
            let loc = match open {
                Some(o) => loc_tl(self.tok(o), rhs.loc),
                None => loc_ll(params[0].1, rhs.loc),
            };
            return Ok(Expr { kind: ExprKind::Lambda { params, parenthesized: open.is_some(), body: bx(rhs) }, loc });
        }
        if Self::is_expression_start(self.ntk()?) {
            self.OrExpression()
        } else {
            self.la1(16);
            self.fail()
        }
    }

    #[allow(non_snake_case, clippy::type_complexity)]
    fn LambdaExpressionParameterList(&mut self) -> R<(Option<usize>, Vec<(String, Loc)>, Option<usize>)> {
        let mut params = Vec::new();
        match self.ntk()? {
            OPEN_PAREN => {
                let open = self.consume(OPEN_PAREN)?;
                if self.ntk()? == ID {
                    let p = self.Identifier()?;
                    params.push(ident_param(p));
                    loop {
                        if self.ntk()? != COMMA {
                            self.la1(17);
                            break;
                        }
                        self.consume(COMMA)?;
                        let p = self.Identifier()?;
                        params.push(ident_param(p));
                    }
                } else {
                    self.la1(18);
                }
                let close = self.consume(CLOSE_PAREN)?;
                Ok((Some(open), params, Some(close)))
            }
            ID => {
                let p = self.Identifier()?;
                Ok((None, vec![ident_param(p)], None))
            }
            _ => {
                self.la1(19);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn DotVariable(&mut self, exp: Expr) -> R<Expr> {
        self.consume(DOT)?;
        let t = match self.ntk()? {
            ID => self.consume(ID)?,
            TIMES => self.consume(TIMES)?,
            DOUBLE_STAR => self.consume(DOUBLE_STAR)?,
            FALSE | TRUE | LESS_THAN | LESS_THAN_EQUALS | ESCAPED_GT | ESCAPED_GTE | IN | AS | USING => {
                let t = match self.ntk()? {
                    k @ (LESS_THAN | LESS_THAN_EQUALS | ESCAPED_GT | ESCAPED_GTE | FALSE | TRUE | IN | AS | USING) => {
                        self.consume(k)?
                    }
                    _ => {
                        self.la1(20);
                        return self.fail();
                    }
                };
                let image = &self.tok(t).image;
                if !image.chars().next().is_some_and(lexer::java_is_letter) {
                    return Err(self.err_tok(format!("{image} is not a valid identifier."), t));
                }
                t
            }
            _ => {
                self.la1(21);
                return self.fail();
            }
        };
        self.not_list_literal(&exp, "hash")?;
        self.not_string_literal(&exp, "hash")?;
        self.not_boolean_literal(&exp, "hash")?;
        let loc = loc_lt(exp.loc, self.tok(t));
        let key = self.tok(t).image.clone();
        Ok(Expr { kind: ExprKind::Dot { target: bx(exp), key }, loc })
    }

    #[allow(non_snake_case)]
    fn DynamicKey(&mut self, exp: Expr) -> R<Expr> {
        self.consume(OPEN_BRACKET)?;
        let arg = self.Expression()?;
        let t = self.consume(CLOSE_BRACKET)?;
        self.not_boolean_literal(&exp, "list or hash")?;
        self.not_number_literal(&exp, "list or hash")?;
        let loc = loc_lt(exp.loc, self.tok(t));
        Ok(Expr { kind: ExprKind::DynamicKey { target: bx(exp), key: bx(arg) }, loc })
    }

    #[allow(non_snake_case)]
    fn MethodArgs(&mut self, exp: Expr) -> R<Expr> {
        self.consume(OPEN_PAREN)?;
        let args = self.PositionalArgs()?;
        let end = self.consume(CLOSE_PAREN)?;
        let loc = loc_lt(exp.loc, self.tok(end));
        Ok(Expr { kind: ExprKind::MethodCall { target: bx(exp), args }, loc })
    }

    #[allow(non_snake_case)]
    fn StringLiteral(&mut self, interpolate: bool) -> R<Expr> {
        let (t, raw) = match self.ntk()? {
            STRING_LITERAL => (self.consume(STRING_LITERAL)?, false),
            RAW_STRING => (self.consume(RAW_STRING)?, true),
            _ => {
                self.la1(22);
                return self.fail();
            }
        };
        let tok = self.tok(t).clone();
        let image: Vec<char> = tok.image.chars().collect();
        let value = if raw {
            image[2..image.len() - 1].iter().collect::<String>()
        } else {
            let inner: String = image[1..image.len() - 1].iter().collect();
            ftl_string_literal_dec(&inner).map_err(|msg| self.err_tok(msg, t))?
        };
        let loc = loc_tt(&tok, &tok);
        let mut dynamic = None;
        if interpolate && !raw {
            use InterpolationSyntax::*;
            let syn = self.cfg.interpolation_syntax;
            if (syn == Legacy || syn == Dollar) && tok.image.contains("${")
                || syn == Legacy && tok.image.contains("#{")
                || syn == SquareBracket && tok.image.contains("[=")
            {
                dynamic = self.parse_string_literal_value(&value, loc)?;
            }
        }
        Ok(Expr { kind: ExprKind::String { value, dynamic }, loc })
    }

    /// `StringLiteral.parseValue`: a nested parser over the decoded value, in `NO_DIRECTIVE` mode.
    fn parse_string_literal_value(&mut self, value: &str, loc: Loc) -> R<Option<Vec<StringPart>>> {
        use InterpolationSyntax::*;
        let syn = self.cfg.interpolation_syntax;
        if !(value.chars().count() > 3
            && ((syn == Legacy || syn == Dollar) && (value.contains("${") || syn == Legacy && value.contains("#{"))
                || syn == SquareBracket && value.contains("[=")))
        {
            return Ok(None);
        }
        let mut lexer = Lexer::new_at(value, self.cfg.tab_size, loc.begin_line, loc.begin_column + 1);
        lexer.incompatible_improvements = self.cfg.incompatible_improvements;
        let mut child = Parser::new(self.cfg, self.source_name, lexer, false);
        // setupStringLiteralMode
        child.ts.initial_naming_convention = self.ts.initial_naming_convention;
        child.ts.naming_convention = self.ts.naming_convention;
        child.ts.naming_convention_estabilisher = self.ts.naming_convention_estabilisher.clone();
        child.ts.SwitchTo(lexer::NO_DIRECTIVE);
        child.output_format = self.output_format.clone();
        child.recalculate_auto_escaping_field();
        if child.incompatible_improvements < V_2_3_24 {
            child.incompatible_improvements = V_2_3_0;
        }
        child.iterator_block_contexts = self.iterator_block_contexts.clone();
        let result = child.StaticTextAndInterpolations();
        // tearDownStringLiteralMode
        self.ts.naming_convention = child.ts.naming_convention;
        self.ts.naming_convention_estabilisher = child.ts.naming_convention_estabilisher.clone();
        Ok(Some(result?))
    }

    #[allow(non_snake_case)]
    fn BooleanLiteral(&mut self) -> R<Expr> {
        let (t, v) = match self.ntk()? {
            FALSE => (self.consume(FALSE)?, false),
            TRUE => (self.consume(TRUE)?, true),
            _ => {
                self.la1(23);
                return self.fail();
            }
        };
        let tok = self.tok(t);
        Ok(Expr { kind: ExprKind::Boolean(v), loc: loc_tt(tok, tok) })
    }

    #[allow(non_snake_case)]
    fn HashLiteral(&mut self) -> R<Expr> {
        let begin = self.consume(OPENING_CURLY_BRACKET)?;
        let mut entries = Vec::new();
        if Self::is_expression_start(self.ntk()?) {
            let key = self.Expression()?;
            match self.ntk()? {
                COMMA => {
                    self.consume(COMMA)?;
                }
                COLON => {
                    self.consume(COLON)?;
                }
                _ => {
                    self.la1(24);
                    return self.fail();
                }
            }
            let value = self.Expression()?;
            self.string_literal_only(&key)?;
            entries.push((key, value));
            loop {
                if self.ntk()? != COMMA {
                    self.la1(25);
                    break;
                }
                self.consume(COMMA)?;
                let key = self.Expression()?;
                match self.ntk()? {
                    COMMA => {
                        self.consume(COMMA)?;
                    }
                    COLON => {
                        self.consume(COLON)?;
                    }
                    _ => {
                        self.la1(26);
                        return self.fail();
                    }
                }
                let value = self.Expression()?;
                self.string_literal_only(&key)?;
                entries.push((key, value));
            }
        } else {
            self.la1(27);
        }
        let end = self.consume(CLOSING_CURLY_BRACKET)?;
        Ok(Expr { kind: ExprKind::Hash(entries), loc: loc_tt(self.tok(begin), self.tok(end)) })
    }

    // ---------------------------------------------------------------------------------------------------------
    // Interpolations and directives

    #[allow(non_snake_case)]
    fn StringOutput(&mut self) -> R<Element> {
        let (begin, exp, end) = match self.ntk()? {
            DOLLAR_INTERPOLATION_OPENING => {
                let b = self.consume(DOLLAR_INTERPOLATION_OPENING)?;
                let e = self.Expression()?;
                let end = self.consume(CLOSING_CURLY_BRACKET)?;
                (b, e, end)
            }
            SQUARE_BRACKET_INTERPOLATION_OPENING => {
                let b = self.consume(SQUARE_BRACKET_INTERPOLATION_OPENING)?;
                let e = self.Expression()?;
                let end = self.consume(CLOSE_BRACKET)?;
                (b, e, end)
            }
            _ => {
                self.la1(28);
                return self.fail();
            }
        };
        self.not_hash_literal(&exp, STRING_COERCABLE_TYPES_DESC)?;
        self.not_list_literal(&exp, STRING_COERCABLE_TYPES_DESC)?;
        let escaped = self.escaped_expression(&exp)?;
        Ok(Element::new(
            ElementKind::Interpolation {
                exp,
                escaped,
                output_format: self.output_format.clone(),
                auto_escape: self.auto_escaping,
                square_bracket_syntax: self.cfg.interpolation_syntax == InterpolationSyntax::SquareBracket,
            },
            loc_tt(self.tok(begin), self.tok(end)),
            Vec::new(),
        ))
    }

    #[allow(non_snake_case)]
    fn NumericalOutput(&mut self) -> R<Element> {
        let begin = self.consume(HASH_INTERPOLATION_OPENING)?;
        let exp = self.Expression()?;
        self.number_literal_only(&exp)?;
        let mut fmt = None;
        if self.ntk()? == SEMICOLON {
            self.consume(SEMICOLON)?;
            fmt = Some(self.consume(ID)?);
        } else {
            self.la1(29);
        }
        let end = self.consume(CLOSING_CURLY_BRACKET)?;
        let auto_esc_of = (self.auto_escaping && self.output_format.is_markup()).then(|| self.output_format.clone());
        let format = match fmt {
            None => None,
            Some(f) => Some(self.numerical_format(f)?),
        };
        Ok(Element::new(
            ElementKind::NumericalInterpolation { exp, format, auto_escape_format: auto_esc_of },
            loc_tt(self.tok(begin), self.tok(end)),
            Vec::new(),
        ))
    }

    fn numerical_format(&self, f: usize) -> R<(i32, i32)> {
        let image = self.tok(f).image.clone();
        let invalid_spec = || self.err_tok(format!("Invalid format specifier {image}"), f);
        let mut min_frac: i32 = -1;
        let mut max_frac: i32 = -1;
        let mut ty = '-';
        // StringTokenizer(image, "mM", true)
        let mut tokens = Vec::new();
        let mut cur = String::new();
        for c in image.chars() {
            if c == 'm' || c == 'M' {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
                tokens.push(c.to_string());
            } else {
                cur.push(c);
            }
        }
        if !cur.is_empty() {
            tokens.push(cur);
        }
        for token in tokens {
            if ty != '-' {
                let n = java_parse_int(&token)
                    .ok_or_else(|| self.err_tok(format!("Invalid number in the format specifier {image}"), f))?;
                match ty {
                    'm' => {
                        if min_frac != -1 {
                            return Err(invalid_spec());
                        }
                        min_frac = n;
                    }
                    _ => {
                        if max_frac != -1 {
                            return Err(invalid_spec());
                        }
                        max_frac = n;
                    }
                }
                ty = '-';
            } else if token == "m" {
                ty = 'm';
            } else if token == "M" {
                ty = 'M';
            } else {
                return Err(invalid_spec());
            }
        }
        if max_frac == -1 {
            if min_frac == -1 {
                return Err(self.err_tok("Invalid format specification, at least one of m and M must be specified!", f));
            }
            max_frac = min_frac;
        } else if min_frac == -1 {
            min_frac = 0;
        }
        if min_frac > max_frac {
            return Err(self.err_tok("Invalid format specification, min cannot be greater than max!", f));
        }
        if min_frac > 50 || max_frac > 50 {
            return Err(self.err_tok("Cannot specify more than 50 fraction digits", f));
        }
        Ok((min_frac, max_frac))
    }

    #[allow(non_snake_case)]
    fn If(&mut self) -> R<Element> {
        let start = self.consume(IF)?;
        let condition = self.Expression()?;
        let end = self.consume(DIRECTIVE_END)?;
        let children = self.MixedContentElements()?;
        let loc = self.loc_with_children(start, end, &children);
        let mut blocks = vec![Element::new(
            ElementKind::Conditional { condition: Some(condition), kind: ConditionKind::If },
            loc,
            children,
        )];
        loop {
            if self.ntk()? != ELSE_IF {
                self.la1(30);
                break;
            }
            let t = self.consume(ELSE_IF)?;
            let condition = self.Expression()?;
            let end = self.LooseDirectiveEnd()?;
            let children = self.MixedContentElements()?;
            let loc = self.loc_with_children(t, end, &children);
            blocks.push(Element::new(
                ElementKind::Conditional { condition: Some(condition), kind: ConditionKind::ElseIf },
                loc,
                children,
            ));
        }
        if self.ntk()? == ELSE {
            let t = self.consume(ELSE)?;
            let children = self.MixedContentElements()?;
            let loc = self.loc_with_children(t, t, &children);
            blocks.push(Element::new(
                ElementKind::Conditional { condition: None, kind: ConditionKind::Else },
                loc,
                children,
            ));
        } else {
            self.la1(31);
        }
        let end = self.consume(END_IF)?;
        Ok(Element::new(ElementKind::If, loc_tt(self.tok(start), self.tok(end)), blocks))
    }

    /// `setLocation(template, tagBegin, tagEnd, children)`.
    fn loc_with_children(&self, begin: usize, end: usize, children: &[Element]) -> Loc {
        match children.last() {
            Some(last) => loc_tl(self.tok(begin), last.loc),
            None => loc_tt(self.tok(begin), self.tok(end)),
        }
    }

    #[allow(non_snake_case)]
    fn Attempt(&mut self) -> R<Element> {
        let start = self.consume(ATTEMPT)?;
        let children = self.MixedContentElements()?;
        let recovery = self.Recover()?;
        let end = match self.ntk()? {
            END_RECOVER => self.consume(END_RECOVER)?,
            END_ATTEMPT => self.consume(END_ATTEMPT)?,
            _ => {
                self.la1(32);
                return self.fail();
            }
        };
        let attempted = as_single_element(children);
        Ok(Element::new(ElementKind::Attempt, loc_tt(self.tok(start), self.tok(end)), vec![attempted, recovery]))
    }

    #[allow(non_snake_case)]
    fn Recover(&mut self) -> R<Element> {
        let start = self.consume(RECOVER)?;
        let children = self.MixedContentElements()?;
        let loc = self.loc_with_children(start, start, &children);
        Ok(Element::new(ElementKind::Recover, loc, children))
    }

    #[allow(non_snake_case)]
    fn List(&mut self) -> R<Element> {
        let start = self.consume(LIST)?;
        let exp = self.Expression()?;
        let mut loop_var = None;
        let mut loop_var2 = None;
        if self.ntk()? == AS {
            self.consume(AS)?;
            loop_var = Some(self.consume(ID)?);
            if self.ntk()? == COMMA {
                self.consume(COMMA)?;
                loop_var2 = Some(self.consume(ID)?);
            } else {
                self.la1(33);
            }
        } else {
            self.la1(34);
        }
        self.consume(DIRECTIVE_END)?;
        let ic = self.push_iterator_block_context();
        if let Some(lv) = loop_var {
            let name = self.tok(lv).image.clone();
            self.ctx(ic).loop_var_name = Some(name.clone());
            self.breakable_directive_nesting += 1;
            self.continuable_directive_nesting += 1;
            if let Some(lv2) = loop_var2 {
                let name2 = self.tok(lv2).image.clone();
                self.ctx(ic).loop_var2_name = Some(name2.clone());
                self.ctx(ic).hash_listing = true;
                if name2 == name {
                    return Err(self.err_tok(
                        format!("The key and value loop variable names must differ, but both were: {name}"),
                        start,
                    ));
                }
            }
        }
        let children = self.MixedContentElements()?;
        let ic_kind = self.ctx(ic).kind;
        if loop_var.is_some() {
            self.breakable_directive_nesting -= 1;
            self.continuable_directive_nesting -= 1;
        } else if ic_kind != IterKind::Items {
            return Err(self.err_tok(
                "#list must have either \"as loopVar\" parameter or nested #items that belongs to it.",
                start,
            ));
        }
        let hash_listing = self.ctx(ic).hash_listing;
        self.pop_iterator_block_context();
        let mut else_of_list = None;
        if self.ntk()? == ELSE {
            else_of_list = Some(self.ElseOfList()?);
        } else {
            self.la1(35);
        }
        let end = self.consume(END_LIST)?;
        let loc = loc_tt(self.tok(start), self.tok(end));
        let list = Element::new(
            ElementKind::List {
                exp,
                loop_var: loop_var.map(|t| self.tok(t).image.clone()),
                loop_var2: loop_var2.map(|t| self.tok(t).image.clone()),
                hash_listing,
                for_each: false,
            },
            loc,
            children,
        );
        Ok(match else_of_list {
            None => list,
            Some(e) => Element::new(ElementKind::ListElseContainer, loc, vec![list, e]),
        })
    }

    #[allow(non_snake_case)]
    fn ElseOfList(&mut self) -> R<Element> {
        let start = self.consume(ELSE)?;
        let children = self.MixedContentElements()?;
        let loc = self.loc_with_children(start, start, &children);
        Ok(Element::new(ElementKind::ElseOfList, loc, children))
    }

    #[allow(non_snake_case)]
    fn ForEach(&mut self) -> R<Element> {
        let start = self.consume(FOREACH)?;
        let loop_var = self.consume(ID)?;
        self.consume(IN)?;
        let exp = self.Expression()?;
        self.consume(DIRECTIVE_END)?;
        let ic = self.push_iterator_block_context();
        let name = self.tok(loop_var).image.clone();
        self.ctx(ic).loop_var_name = Some(name.clone());
        self.ctx(ic).kind = IterKind::ForEach;
        self.breakable_directive_nesting += 1;
        self.continuable_directive_nesting += 1;
        let children = self.MixedContentElements()?;
        let end = self.consume(END_FOREACH)?;
        self.breakable_directive_nesting -= 1;
        self.continuable_directive_nesting -= 1;
        self.pop_iterator_block_context();
        Ok(Element::new(
            ElementKind::List { exp, loop_var: Some(name), loop_var2: None, hash_listing: false, for_each: true },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn Items(&mut self) -> R<Element> {
        let start = self.consume(ITEMS)?;
        let loop_var = self.consume(ID)?;
        let mut loop_var2 = None;
        if self.ntk()? == COMMA {
            self.consume(COMMA)?;
            loop_var2 = Some(self.consume(ID)?);
        } else {
            self.la1(36);
        }
        self.consume(DIRECTIVE_END)?;
        let Some(ic) = self.peek_iterator_block_context() else {
            return Err(self.err_tok("#items must be inside a #list block.", start));
        };
        if self.ctx(ic).loop_var_name.is_some() {
            let msg = match self.ctx(ic).kind {
                IterKind::ForEach => format!("{} doesn't support nested #items.", self.for_each_directive_symbol()),
                IterKind::Items => "Can't nest #items into each other when they belong to the same #list.".into(),
                _ => "The parent #list of the #items must not have \"as loopVar\" parameter.".into(),
            };
            return Err(self.err_tok(msg, start));
        }
        let name = self.tok(loop_var).image.clone();
        self.ctx(ic).kind = IterKind::Items;
        self.ctx(ic).loop_var_name = Some(name.clone());
        let mut name2 = None;
        if let Some(lv2) = loop_var2 {
            let n2 = self.tok(lv2).image.clone();
            self.ctx(ic).loop_var2_name = Some(n2.clone());
            self.ctx(ic).hash_listing = true;
            if n2 == name {
                return Err(self.err_tok(
                    format!("The key and value loop variable names must differ, but both were: {name}"),
                    start,
                ));
            }
            name2 = Some(n2);
        }
        self.breakable_directive_nesting += 1;
        self.continuable_directive_nesting += 1;
        let children = self.MixedContentElements()?;
        let end = self.consume(END_ITEMS)?;
        self.breakable_directive_nesting -= 1;
        self.continuable_directive_nesting -= 1;
        self.ctx(ic).loop_var_name = None;
        self.ctx(ic).loop_var2_name = None;
        Ok(Element::new(
            ElementKind::Items { loop_var: name, loop_var2: name2 },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn Sep(&mut self) -> R<Element> {
        let start = self.consume(SEP)?;
        if self.peek_iterator_block_context().is_none() {
            return Err(self.err_tok(
                format!("#sep must be inside a #list (or {}) block.", self.for_each_directive_symbol()),
                start,
            ));
        }
        let children = self.MixedContentElements()?;
        let mut end = None;
        if self.ntk()? == END_SEP {
            end = Some(self.consume(END_SEP)?);
        } else {
            self.la1(37);
        }
        let loc = match end {
            Some(e) => loc_tt(self.tok(start), self.tok(e)),
            None => self.loc_with_children(start, start, &children),
        };
        Ok(Element::new(ElementKind::Sep, loc, children))
    }

    #[allow(non_snake_case)]
    fn Visit(&mut self) -> R<Element> {
        let start = self.consume(VISIT)?;
        let node = self.Expression()?;
        let mut namespaces = None;
        if self.ntk()? == USING {
            self.consume(USING)?;
            namespaces = Some(self.Expression()?);
        } else {
            self.la1(38);
        }
        let end = self.LooseDirectiveEnd()?;
        Ok(Element::new(ElementKind::Visit { node, namespaces }, loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Recurse(&mut self) -> R<Element> {
        let mut node = None;
        let mut namespaces = None;
        let mut end = None;
        let start = match self.ntk()? {
            SIMPLE_RECURSE => self.consume(SIMPLE_RECURSE)?,
            RECURSE => {
                let s = self.consume(RECURSE)?;
                if Self::is_expression_start(self.ntk()?) {
                    node = Some(self.Expression()?);
                } else {
                    self.la1(39);
                }
                if self.ntk()? == USING {
                    self.consume(USING)?;
                    namespaces = Some(self.Expression()?);
                } else {
                    self.la1(40);
                }
                end = Some(self.LooseDirectiveEnd()?);
                s
            }
            _ => {
                self.la1(41);
                return self.fail();
            }
        };
        let end = end.unwrap_or(start);
        Ok(Element::new(ElementKind::Recurse { node, namespaces }, loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn FallBack(&mut self) -> R<Element> {
        let tok = self.consume(FALLBACK)?;
        if !self.in_macro {
            return Err(self.err_tok("Cannot fall back outside a macro.", tok));
        }
        Ok(Element::new(ElementKind::Fallback, loc_tt(self.tok(tok), self.tok(tok)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Break(&mut self) -> R<Element> {
        let start = self.consume(BREAK)?;
        if self.breakable_directive_nesting < 1 {
            return Err(self.err_tok(
                format!(
                    "{} must be nested inside a directive that supports it:  #list with \"as\", #items, #switch (or \
                     the deprecated {})",
                    self.tok(start).image,
                    self.for_each_directive_symbol()
                ),
                start,
            ));
        }
        Ok(Element::new(ElementKind::Break, loc_tt(self.tok(start), self.tok(start)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Continue(&mut self) -> R<Element> {
        let start = self.consume(CONTINUE)?;
        if self.continuable_directive_nesting < 1 {
            return Err(self.err_tok(
                format!(
                    "{} must be nested inside a directive that supports it:  #list with \"as\", #items (or the \
                     deprecated {})",
                    self.tok(start).image,
                    self.for_each_directive_symbol()
                ),
                start,
            ));
        }
        Ok(Element::new(ElementKind::Continue, loc_tt(self.tok(start), self.tok(start)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Return(&mut self) -> R<Element> {
        let mut exp = None;
        let (start, end) = match self.ntk()? {
            SIMPLE_RETURN => {
                let s = self.consume(SIMPLE_RETURN)?;
                (s, s)
            }
            RETURN => {
                let s = self.consume(RETURN)?;
                exp = Some(self.Expression()?);
                let e = self.LooseDirectiveEnd()?;
                (s, e)
            }
            _ => {
                self.la1(42);
                return self.fail();
            }
        };
        if self.in_macro {
            if exp.is_some() {
                return Err(self.err_tok("A macro cannot return a value", start));
            }
        } else if self.in_function {
            if exp.is_none() {
                return Err(self.err_tok("A function must return a value", start));
            }
        } else if exp.is_none() {
            return Err(self.err_tok("A return instruction can only occur inside a macro or function", start));
        }
        Ok(Element::new(ElementKind::Return(exp), loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Stop(&mut self) -> R<Element> {
        let mut exp = None;
        let start = match self.ntk()? {
            HALT => self.consume(HALT)?,
            STOP => {
                let s = self.consume(STOP)?;
                exp = Some(self.Expression()?);
                self.LooseDirectiveEnd()?;
                s
            }
            _ => {
                self.la1(43);
                return self.fail();
            }
        };
        Ok(Element::new(ElementKind::Stop(exp), loc_tt(self.tok(start), self.tok(start)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Nested(&mut self) -> R<Element> {
        let (t, result) = match self.ntk()? {
            SIMPLE_NESTED => {
                let t = self.consume(SIMPLE_NESTED)?;
                (t, Element::new(ElementKind::Nested(None), loc_tt(self.tok(t), self.tok(t)), Vec::new()))
            }
            NESTED => {
                let t = self.consume(NESTED)?;
                let params = self.PositionalArgs()?;
                let end = self.LooseDirectiveEnd()?;
                (t, Element::new(ElementKind::Nested(Some(params)), loc_tt(self.tok(t), self.tok(end)), Vec::new()))
            }
            _ => {
                self.la1(44);
                return self.fail();
            }
        };
        if !self.in_macro {
            return Err(self.err_tok(format!("Cannot use a {} instruction outside a macro.", self.tok(t).image), t));
        }
        Ok(result)
    }

    #[allow(non_snake_case)]
    fn Flush(&mut self) -> R<Element> {
        let t = self.consume(FLUSH)?;
        Ok(Element::new(ElementKind::Flush, loc_tt(self.tok(t), self.tok(t)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Trim(&mut self) -> R<Element> {
        let (t, left, right) = match self.ntk()? {
            TRIM => (self.consume(TRIM)?, true, true),
            LTRIM => (self.consume(LTRIM)?, true, false),
            RTRIM => (self.consume(RTRIM)?, false, true),
            NOTRIM => (self.consume(NOTRIM)?, false, false),
            _ => {
                self.la1(45);
                return self.fail();
            }
        };
        Ok(Element::new(ElementKind::Trim { left, right }, loc_tt(self.tok(t), self.tok(t)), Vec::new()))
    }

    fn assign_op_and_value(&mut self, sites: [usize; 3]) -> R<(usize, AssignOp, Option<Expr>)> {
        match self.ntk()? {
            EQUALS | PLUS_EQUALS | MINUS_EQUALS | TIMES_EQUALS | DIV_EQUALS | MOD_EQUALS => {
                let op = match self.ntk()? {
                    EQUALS => AssignOp::Equals,
                    PLUS_EQUALS => AssignOp::PlusEquals,
                    MINUS_EQUALS => AssignOp::Arithmetic(ArithmeticOp::Subtraction),
                    TIMES_EQUALS => AssignOp::Arithmetic(ArithmeticOp::Multiplication),
                    DIV_EQUALS => AssignOp::Arithmetic(ArithmeticOp::Division),
                    MOD_EQUALS => AssignOp::Arithmetic(ArithmeticOp::Modulo),
                    _ => {
                        self.la1(sites[0]);
                        return self.fail();
                    }
                };
                let k = self.ntk()?;
                let t = self.consume(k)?;
                let exp = self.Expression()?;
                Ok((t, op, Some(exp)))
            }
            PLUS_PLUS | MINUS_MINUS => {
                let op = match self.ntk()? {
                    PLUS_PLUS => AssignOp::PlusPlus,
                    MINUS_MINUS => AssignOp::MinusMinus,
                    _ => {
                        self.la1(sites[1]);
                        return self.fail();
                    }
                };
                let k = self.ntk()?;
                let t = self.consume(k)?;
                Ok((t, op, None))
            }
            _ => {
                self.la1(sites[2]);
                self.fail()
            }
        }
    }

    fn var_name(exp: &Expr) -> String {
        match &exp.kind {
            ExprKind::String { value, .. } => value.clone(),
            ExprKind::Identifier(name) => name.clone(),
            _ => unreachable!(),
        }
    }

    #[allow(non_snake_case)]
    fn Assign(&mut self) -> R<Element> {
        let (start, scope) = match self.ntk()? {
            ASSIGN => (self.consume(ASSIGN)?, Scope::Namespace),
            GLOBALASSIGN => (self.consume(GLOBALASSIGN)?, Scope::Global),
            LOCALASSIGN => {
                let s = self.consume(LOCALASSIGN)?;
                if !self.in_macro && !self.in_function {
                    return Err(self.err_tok("Local variable assigned outside a macro.", s));
                }
                (s, Scope::Local)
            }
            _ => {
                self.la1(46);
                return self.fail();
            }
        };
        let name_exp = self.IdentifierOrStringLiteral()?;
        let var_name = Self::var_name(&name_exp);
        let mut ns_exp = None;
        match self.ntk()? {
            EQUALS | PLUS_EQUALS | MINUS_EQUALS | TIMES_EQUALS | DIV_EQUALS | MOD_EQUALS | PLUS_PLUS | MINUS_MINUS => {
                let mut assignments = Vec::new();
                let (op_tok, op, exp) = self.assign_op_and_value([47, 48, 49])?;
                let loc = match &exp {
                    Some(e) => loc_ll(name_exp.loc, e.loc),
                    None => loc_lt(name_exp.loc, self.tok(op_tok)),
                };
                assignments.push(Element::new(
                    ElementKind::Assignment { var_name, op, value: exp, scope, namespace: None },
                    loc,
                    Vec::new(),
                ));
                while self.jj_2(11, MAX_LA)? {
                    if self.ntk()? == COMMA {
                        self.consume(COMMA)?;
                    } else {
                        self.la1(50);
                    }
                    let name_exp = self.IdentifierOrStringLiteral()?;
                    let var_name = Self::var_name(&name_exp);
                    let (op_tok, op, exp) = self.assign_op_and_value([51, 52, 53])?;
                    let loc = match &exp {
                        Some(e) => loc_ll(name_exp.loc, e.loc),
                        None => loc_lt(name_exp.loc, self.tok(op_tok)),
                    };
                    assignments.push(Element::new(
                        ElementKind::Assignment { var_name, op, value: exp, scope, namespace: None },
                        loc,
                        Vec::new(),
                    ));
                }
                if self.ntk()? == IN {
                    let id = self.consume(IN)?;
                    ns_exp = Some(self.Expression()?);
                    if scope != Scope::Namespace {
                        return Err(self.err_tok("Cannot assign to namespace here.", id));
                    }
                } else {
                    self.la1(54);
                }
                let end = self.LooseDirectiveEnd()?;
                let loc = loc_tt(self.tok(start), self.tok(end));
                if assignments.len() == 1 {
                    let mut a = assignments.pop().unwrap();
                    if let ElementKind::Assignment { namespace, .. } = &mut a.kind {
                        *namespace = ns_exp;
                    }
                    a.loc = loc;
                    Ok(a)
                } else {
                    for a in &mut assignments {
                        if let ElementKind::Assignment { namespace, .. } = &mut a.kind {
                            *namespace = ns_exp.clone();
                        }
                    }
                    Ok(Element::new(ElementKind::AssignmentInstruction { scope, namespace: ns_exp }, loc, assignments))
                }
            }
            IN | DIRECTIVE_END => {
                if self.ntk()? == IN {
                    let id = self.consume(IN)?;
                    ns_exp = Some(self.Expression()?);
                    if scope != Scope::Namespace {
                        return Err(self.err_tok("Cannot assign to namespace here.", id));
                    }
                } else {
                    self.la1(55);
                }
                self.consume(DIRECTIVE_END)?;
                let children = self.MixedContentElements()?;
                let end = match self.ntk()? {
                    END_LOCAL => {
                        let e = self.consume(END_LOCAL)?;
                        if scope != Scope::Local {
                            return Err(self.err_tok("Mismatched assignment tags.", e));
                        }
                        e
                    }
                    END_ASSIGN => {
                        let e = self.consume(END_ASSIGN)?;
                        if scope != Scope::Namespace {
                            return Err(self.err_tok("Mismatched assignment tags.", e));
                        }
                        e
                    }
                    END_GLOBAL => {
                        let e = self.consume(END_GLOBAL)?;
                        if scope != Scope::Global {
                            return Err(self.err_tok("Mismatched assignment tags", e));
                        }
                        e
                    }
                    _ => {
                        self.la1(56);
                        return self.fail();
                    }
                };
                Ok(Element::new(
                    ElementKind::BlockAssignment {
                        var_name,
                        scope,
                        namespace: ns_exp,
                        markup_output_format: self.markup_output_format(),
                    },
                    loc_tt(self.tok(start), self.tok(end)),
                    children,
                ))
            }
            _ => {
                self.la1(57);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn Include(&mut self) -> R<Element> {
        let start = self.consume(_INCLUDE)?;
        let name = self.Expression()?;
        let (mut parse, mut encoding, mut ignore_missing) = (None, None, None);
        if self.ntk()? == SEMICOLON {
            self.consume(SEMICOLON)?;
        } else {
            self.la1(58);
        }
        loop {
            if self.ntk()? != ID {
                self.la1(59);
                break;
            }
            let att = self.consume(ID)?;
            self.consume(EQUALS)?;
            let exp = self.Expression()?;
            let att_string = self.tok(att).image.clone();
            if att_string.eq_ignore_ascii_case("parse") {
                parse = Some(exp);
            } else if att_string.eq_ignore_ascii_case("encoding") {
                encoding = Some(exp);
            } else if att_string.eq_ignore_ascii_case("ignore_missing") || att_string == "ignoreMissing" {
                self.check_naming_convention(att)?;
                ignore_missing = Some(exp);
            } else {
                return Err(self.err_tok(
                    format!(
                        "Unsupported named #include parameter: \"{att_string}\". Supported parameters are: \"parse\", \
                         \"encoding\", \"ignore_missing\"."
                    ),
                    att,
                ));
            }
        }
        let end = self.LooseDirectiveEnd()?;
        // `new Include(...)`: a literal encoding is evaluated now and must be a string.
        if let Some(enc) = &encoding
            && enc.is_literal()
            && matches!(parse_time_eval(enc), Ok(m) if !matches!(m, ParseTimeModel::String(_)))
        {
            return Err(self.err_loc("Expected a string as the value of the \"encoding\" argument", enc.loc));
        }
        Ok(Element::new(
            ElementKind::Include { name, encoding, parse, ignore_missing },
            loc_tt(self.tok(start), self.tok(end)),
            Vec::new(),
        ))
    }

    #[allow(non_snake_case)]
    fn Import(&mut self) -> R<Element> {
        let start = self.consume(IMPORT)?;
        let name = self.Expression()?;
        self.consume(AS)?;
        let ns = self.consume(ID)?;
        let end = self.LooseDirectiveEnd()?;
        let namespace = self.tok(ns).image.clone();
        self.imports.push(namespace.clone());
        Ok(Element::new(ElementKind::Import { name, namespace }, loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Macro(&mut self) -> R<Element> {
        let (start, is_function) = match self.ntk()? {
            MACRO => (self.consume(MACRO)?, false),
            FUNCTION => (self.consume(FUNCTION)?, true),
            _ => {
                self.la1(60);
                return self.fail();
            }
        };
        if self.in_macro || self.in_function {
            return Err(self.err_tok("Macro or function definitions can't be nested into each other.", start));
        }
        if is_function {
            self.in_function = true;
        } else {
            self.in_macro = true;
        }
        self.require_args_special_variable = false;
        let name_exp = self.IdentifierOrStringLiteral()?;
        let name = Self::var_name(&name_exp);
        if self.ntk()? == OPEN_PAREN {
            self.consume(OPEN_PAREN)?;
        } else {
            self.la1(61);
        }
        let mut params: Vec<(String, Option<Expr>)> = Vec::new();
        let mut catch_all: Option<String> = None;
        let mut is_catch_all = false;
        let mut has_defaults = false;
        loop {
            if self.ntk()? != ID {
                self.la1(62);
                break;
            }
            let arg = self.consume(ID)?;
            let mut def_value = None;
            if self.ntk()? == ELLIPSIS {
                self.consume(ELLIPSIS)?;
                is_catch_all = true;
            } else {
                self.la1(63);
            }
            if self.ntk()? == EQUALS {
                self.consume(EQUALS)?;
                def_value = Some(self.Expression()?);
                has_defaults = true;
            } else {
                self.la1(64);
            }
            if self.ntk()? == COMMA {
                self.consume(COMMA)?;
            } else {
                self.la1(65);
            }
            if catch_all.is_some() {
                return Err(self.err_tok(
                    "There may only be one \"catch-all\" parameter in a macro declaration, and it must be the last \
                     parameter.",
                    arg,
                ));
            }
            let arg_name = self.tok(arg).image.clone();
            if is_catch_all {
                if def_value.is_some() {
                    return Err(self.err_tok("\"Catch-all\" macro parameter may not have a default value.", arg));
                }
                catch_all = Some(arg_name);
            } else {
                if has_defaults && def_value.is_none() {
                    return Err(self.err_tok(
                        "In a macro declaration, parameters without a default value must all occur before the \
                         parameters with default values.",
                        arg,
                    ));
                }
                match params.iter_mut().find(|(n, _)| *n == arg_name) {
                    Some(p) => p.1 = def_value,
                    None => params.push((arg_name, def_value)),
                }
            }
        }
        if self.ntk()? == CLOSE_PAREN {
            self.consume(CLOSE_PAREN)?;
        } else {
            self.la1(66);
        }
        self.consume(DIRECTIVE_END)?;
        let last_iterator_block_contexts = self.iterator_block_contexts.take();
        let (last_breakable, last_continuable) = (self.breakable_directive_nesting, self.continuable_directive_nesting);
        if self.incompatible_improvements >= 2_003_023 {
            self.breakable_directive_nesting = 0;
            self.continuable_directive_nesting = 0;
        }
        let children = self.MixedContentElements()?;
        let end = match self.ntk()? {
            END_MACRO => {
                let e = self.consume(END_MACRO)?;
                if is_function {
                    return Err(self.err_tok("Expected function end tag here.", e));
                }
                e
            }
            END_FUNCTION => {
                let e = self.consume(END_FUNCTION)?;
                if !is_function {
                    return Err(self.err_tok("Expected macro end tag here.", e));
                }
                e
            }
            _ => {
                self.la1(67);
                return self.fail();
            }
        };
        self.iterator_block_contexts = last_iterator_block_contexts;
        if self.incompatible_improvements >= 2_003_023 {
            self.breakable_directive_nesting = last_breakable;
            self.continuable_directive_nesting = last_continuable;
        }
        self.in_macro = false;
        self.in_function = false;
        self.macros.push(name.clone());
        Ok(Element::new(
            ElementKind::Macro {
                name,
                params,
                catch_all,
                function: is_function,
                requires_args: self.require_args_special_variable,
            },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn Compress(&mut self) -> R<Element> {
        let start = self.consume(COMPRESS)?;
        let children = self.MixedContentElements()?;
        let end = self.consume(END_COMPRESS)?;
        Ok(Element::new(ElementKind::Compress, loc_tt(self.tok(start), self.tok(end)), children))
    }

    #[allow(non_snake_case)]
    fn UnifiedMacroTransform(&mut self) -> R<Element> {
        let start = self.consume(UNIFIED_CALL)?;
        let exp = self.Expression()?;
        let mut cleaned = &exp;
        if let ExprKind::MethodCall { target, .. } = &exp.kind
            && let ExprKind::BuiltIn(bi) = &target.kind
            && bi.class == "BuiltInsForCallables$with_argsBI"
        {
            cleaned = &bi.target;
        }
        let start_tag_name = match &cleaned.kind {
            ExprKind::Identifier(_) => Some(cleaned.canonical_form()),
            ExprKind::Dot { .. } if dot_only_has_identifiers(cleaned) => Some(cleaned.canonical_form()),
            _ => None,
        };
        if self.ntk()? == TERMINATING_WHITESPACE {
            self.consume(TERMINATING_WHITESPACE)?;
        } else {
            self.la1(68);
        }
        let (mut named_args, mut positional_args) = (None, None);
        if self.jj_2(12, MAX_LA)? {
            named_args = Some(self.NamedArgs()?);
        } else {
            positional_args = Some(self.PositionalArgs()?);
        }
        let mut body_params: Option<Vec<String>> = None;
        if self.ntk()? == SEMICOLON {
            self.consume(SEMICOLON)?;
            let mut bp = Vec::new();
            match self.ntk()? {
                ID | TERMINATING_WHITESPACE => {
                    if self.ntk()? == TERMINATING_WHITESPACE {
                        self.consume(TERMINATING_WHITESPACE)?;
                    } else {
                        self.la1(69);
                    }
                    let t = self.consume(ID)?;
                    bp.push(self.tok(t).image.clone());
                    loop {
                        match self.ntk()? {
                            COMMA | TERMINATING_WHITESPACE => {}
                            _ => {
                                self.la1(70);
                                break;
                            }
                        }
                        if self.ntk()? == TERMINATING_WHITESPACE {
                            self.consume(TERMINATING_WHITESPACE)?;
                        } else {
                            self.la1(71);
                        }
                        self.consume(COMMA)?;
                        if self.ntk()? == TERMINATING_WHITESPACE {
                            self.consume(TERMINATING_WHITESPACE)?;
                        } else {
                            self.la1(72);
                        }
                        let t = self.consume(ID)?;
                        bp.push(self.tok(t).image.clone());
                    }
                }
                _ => self.la1(73),
            }
            body_params = Some(bp);
        } else {
            self.la1(74);
        }
        let (end, children) = match self.ntk()? {
            EMPTY_DIRECTIVE_END => (self.consume(EMPTY_DIRECTIVE_END)?, Vec::new()),
            DIRECTIVE_END => {
                self.consume(DIRECTIVE_END)?;
                let mut pushed = 0;
                if let (Some(bp), Some(ctxs)) = (&body_params, &self.iterator_block_contexts)
                    && !ctxs.is_empty()
                {
                    let ctxs_len = ctxs.len();
                    for name in bp.clone() {
                        for ci in (0..ctxs_len).rev() {
                            let ctx = &self.iterator_block_contexts.as_ref().unwrap()[ci];
                            if ctx.loop_var_name.as_deref() == Some(name.as_str()) {
                                if ctx.kind != IterKind::UserDirective {
                                    let i = self.push_iterator_block_context();
                                    self.ctx(i).loop_var_name = Some(name.clone());
                                    self.ctx(i).kind = IterKind::UserDirective;
                                    pushed += 1;
                                }
                                break;
                            }
                        }
                    }
                }
                let children = self.MixedContentElements()?;
                let end = self.consume(UNIFIED_CALL_END)?;
                for _ in 0..pushed {
                    self.pop_iterator_block_context();
                }
                let image: Vec<char> = self.tok(end).image.chars().collect();
                let end_tag_name: String = image[3..image.len() - 1].iter().collect();
                let end_tag_name = lexer::java_trim(&end_tag_name).to_string();
                if !end_tag_name.is_empty() {
                    match &start_tag_name {
                        None => return Err(self.err_tok("Expecting </@>", end)),
                        Some(n) if *n != end_tag_name => {
                            return Err(self.err_tok(format!("Expecting </@> or </@{n}>"), end));
                        }
                        _ => {}
                    }
                }
                (end, children)
            }
            _ => {
                self.la1(75);
                return self.fail();
            }
        };
        Ok(Element::new(
            ElementKind::UnifiedCall { name_exp: exp, positional_args, named_args, body_params, legacy_syntax: false },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn Call(&mut self) -> R<Element> {
        let start = self.consume(CALL)?;
        let id = self.consume(ID)?;
        let macro_name =
            Expr { kind: ExprKind::Identifier(self.tok(id).image.clone()), loc: loc_tt(self.tok(id), self.tok(id)) };
        let (mut named_args, mut positional_args) = (None, None);
        if self.jj_2(14, MAX_LA)? {
            named_args = Some(self.NamedArgs()?);
        } else {
            if self.jj_2(13, MAX_LA)? {
                self.consume(OPEN_PAREN)?;
            }
            positional_args = Some(self.PositionalArgs()?);
            if self.ntk()? == CLOSE_PAREN {
                self.consume(CLOSE_PAREN)?;
            } else {
                self.la1(76);
            }
        }
        let end = self.LooseDirectiveEnd()?;
        Ok(Element::new(
            ElementKind::UnifiedCall {
                name_exp: macro_name,
                positional_args,
                named_args,
                body_params: None,
                legacy_syntax: true,
            },
            loc_tt(self.tok(start), self.tok(end)),
            Vec::new(),
        ))
    }

    #[allow(non_snake_case)]
    fn NamedArgs(&mut self) -> R<Vec<(String, Expr)>> {
        let mut result: Vec<(String, Expr)> = Vec::new();
        loop {
            let t = self.consume(ID)?;
            self.consume(EQUALS)?;
            self.ts.SwitchTo(lexer::NAMED_PARAMETER_EXPRESSION);
            self.ts.in_invocation = true;
            let exp = self.Expression()?;
            let name = self.tok(t).image.clone();
            match result.iter_mut().find(|(n, _)| *n == name) {
                Some(e) => e.1 = exp,
                None => result.push((name, exp)),
            }
            if self.ntk()? != ID {
                self.la1(77);
                break;
            }
        }
        self.ts.in_invocation = false;
        Ok(result)
    }

    #[allow(non_snake_case)]
    fn PositionalArgs(&mut self) -> R<Vec<Expr>> {
        let mut result = Vec::new();
        if Self::is_expression_start(self.ntk()?) {
            result.push(self.Expression()?);
            loop {
                let k = self.ntk()?;
                if !(Self::is_expression_start(k) || k == COMMA) {
                    self.la1(78);
                    break;
                }
                if self.ntk()? == COMMA {
                    self.consume(COMMA)?;
                } else {
                    self.la1(79);
                }
                result.push(self.Expression()?);
            }
        } else {
            self.la1(80);
        }
        Ok(result)
    }

    #[allow(non_snake_case)]
    fn PositionalMaybeLambdaArgs(&mut self) -> R<Vec<Expr>> {
        let mut result = Vec::new();
        if Self::is_expression_start(self.ntk()?) {
            result.push(self.LocalLambdaExpression()?);
            loop {
                let k = self.ntk()?;
                if !(Self::is_expression_start(k) || k == COMMA) {
                    self.la1(81);
                    break;
                }
                if self.ntk()? == COMMA {
                    self.consume(COMMA)?;
                } else {
                    self.la1(82);
                }
                result.push(self.LocalLambdaExpression()?);
            }
        } else {
            self.la1(83);
        }
        Ok(result)
    }

    #[allow(non_snake_case)]
    fn Comment(&mut self) -> R<Element> {
        let start = match self.ntk()? {
            COMMENT => self.consume(COMMENT)?,
            TERSE_COMMENT => self.consume(TERSE_COMMENT)?,
            _ => {
                self.la1(84);
                return self.fail();
            }
        };
        let (end, text) = self.UnparsedContent(start)?;
        Ok(Element::new(ElementKind::Comment(text), loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn NoParse(&mut self) -> R<Element> {
        let start = self.consume(NOPARSE)?;
        let (end, text) = self.UnparsedContent(start)?;
        Ok(Element::new(ElementKind::Text { text, unparsed: true }, loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn Transform(&mut self) -> R<Element> {
        let start = self.consume(TRANSFORM)?;
        let exp = self.Expression()?;
        if self.ntk()? == SEMICOLON {
            self.consume(SEMICOLON)?;
        } else {
            self.la1(85);
        }
        let mut args: Option<Vec<(String, Expr)>> = None;
        loop {
            if self.ntk()? != ID {
                self.la1(86);
                break;
            }
            let name = self.consume(ID)?;
            self.consume(EQUALS)?;
            let arg = self.Expression()?;
            let name = self.tok(name).image.clone();
            let a = args.get_or_insert_with(Vec::new);
            match a.iter_mut().find(|(n, _)| *n == name) {
                Some(e) => e.1 = arg,
                None => a.push((name, arg)),
            }
        }
        let (end, children, has_body) = match self.ntk()? {
            EMPTY_DIRECTIVE_END => (self.consume(EMPTY_DIRECTIVE_END)?, Vec::new(), false),
            DIRECTIVE_END => {
                self.consume(DIRECTIVE_END)?;
                let children = self.MixedContentElements()?;
                (self.consume(END_TRANSFORM)?, children, true)
            }
            _ => {
                self.la1(87);
                return self.fail();
            }
        };
        Ok(Element::new(
            ElementKind::Transform { exp, args, has_body },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn Switch(&mut self) -> R<Element> {
        let start = self.consume(SWITCH)?;
        let exp = self.Expression()?;
        self.consume(DIRECTIVE_END)?;
        let mut ignored = None;
        match self.ntk()? {
            COMMENT | TERSE_COMMENT | STATIC_TEXT_WS => ignored = self.WhitespaceAndComments()?,
            _ => self.la1(88),
        }
        self.breakable_directive_nesting += 1;
        let mut children: Vec<Element> = ignored.map(|m| m.children).unwrap_or_default();
        let first_case_index = children.len();
        let mut default_found = false;
        match self.ntk()? {
            CASE | DEFAUL => {
                loop {
                    let case = self.Case()?;
                    if let ElementKind::Case { condition: None } = case.kind {
                        if default_found {
                            return Err(self.err_tok("You can only have one default case in a switch statement", start));
                        }
                        default_found = true;
                    }
                    children.push(case);
                    match self.ntk()? {
                        CASE | DEFAUL => {}
                        _ => {
                            self.la1(89);
                            break;
                        }
                    }
                }
                if self.ntk()? == STATIC_TEXT_WS {
                    self.consume(STATIC_TEXT_WS)?;
                } else {
                    self.la1(90);
                }
            }
            _ => self.la1(91),
        }
        let end = self.consume(END_SWITCH)?;
        self.breakable_directive_nesting -= 1;
        Ok(Element::new(
            ElementKind::Switch { exp, first_case_index },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn Case(&mut self) -> R<Element> {
        let (start, condition) = match self.ntk()? {
            CASE => {
                let s = self.consume(CASE)?;
                let e = self.Expression()?;
                self.consume(DIRECTIVE_END)?;
                (s, Some(e))
            }
            DEFAUL => (self.consume(DEFAUL)?, None),
            _ => {
                self.la1(92);
                return self.fail();
            }
        };
        let children = self.MixedContentElements()?;
        let loc = self.loc_with_children(start, start, &children);
        Ok(Element::new(ElementKind::Case { condition }, loc, children))
    }

    #[allow(non_snake_case)]
    fn Escape(&mut self) -> R<Element> {
        let start = self.consume(ESCAPE)?;
        if self.output_format.is_markup() && self.auto_escaping {
            return Err(self.err_tok(
                format!(
                    "Using the \"escape\" directive (legacy escaping) is not allowed when auto-escaping is on with a \
                     markup output format ({}), to avoid confusion and double-escaping mistakes.",
                    self.output_format.name()
                ),
                start,
            ));
        }
        let variable = self.consume(ID)?;
        self.consume(AS)?;
        let exp = self.Expression()?;
        self.consume(DIRECTIVE_END)?;
        let escaped = self.escaped_expression(&exp)?;
        let variable = self.tok(variable).image.clone();
        self.escapes.insert(0, EscapeCtx { variable: variable.clone(), escaped_expr: escaped.clone() });
        let children = self.MixedContentElements()?;
        self.escapes.remove(0);
        let end = self.consume(END_ESCAPE)?;
        Ok(Element::new(
            ElementKind::Escape { variable, exp, escaped },
            loc_tt(self.tok(start), self.tok(end)),
            children,
        ))
    }

    #[allow(non_snake_case)]
    fn NoEscape(&mut self) -> R<Element> {
        let start = self.consume(NOESCAPE)?;
        if self.escapes.is_empty() {
            return Err(self.err_tok("#noescape with no matching #escape encountered.", start));
        }
        let escape = self.escapes.remove(0);
        let children = self.MixedContentElements()?;
        let end = self.consume(END_NOESCAPE)?;
        self.escapes.insert(0, escape);
        Ok(Element::new(ElementKind::NoEscape, loc_tt(self.tok(start), self.tok(end)), children))
    }

    #[allow(non_snake_case)]
    fn OutputFormat(&mut self) -> R<Element> {
        let start = self.consume(OUTPUTFORMAT)?;
        let param = self.Expression()?;
        self.consume(DIRECTIVE_END)?;
        if !param.is_literal() {
            return Err(self.err_loc(
                format!("Parameter expression must be parse-time evaluable (constant): {}", param.canonical_form()),
                param.loc,
            ));
        }
        let param_str = match parse_time_eval(&param) {
            Ok(ParseTimeModel::String(s)) => s,
            Ok(m) => {
                return Err(self.err_loc(format!("Parameter must be a string, but was: {}", m.ftl_type()), param.loc));
            }
            Err(cause) => {
                return Err(self.err_loc(
                    format!(
                        "Could not evaluate expression (on parse-time): {}\nUnderlying cause: {cause}",
                        param.canonical_form()
                    ),
                    param.loc,
                ));
            }
        };
        let last_output_format = self.output_format.clone();
        if param_str.starts_with('{') {
            if !param_str.ends_with('}') {
                return Err(self.err_tok(
                    format!("Output format name that starts with '{{' must end with '}}': {param_str}"),
                    start,
                ));
            }
            let inner_name = &param_str[1..param_str.len() - 1];
            let inner = self.get_output_format(inner_name).map_err(|m| self.err_tok(m, start))?;
            if !inner.is_markup() {
                return Err(self.err_tok(
                    format!("The output format inside the {{...}} must be a markup format, but was: {inner}"),
                    start,
                ));
            }
            if !self.output_format.is_markup() {
                return Err(self.err_tok(
                    format!(
                        "The current output format must be a markup format when using {{...}}, but was: {}",
                        self.output_format
                    ),
                    start,
                ));
            }
            let outer = self.output_format.clone();
            self.output_format = OutputFormat::Combined {
                name: Some(format!("{}{{{}}}", outer.name(), inner.name())),
                outer: Box::new(outer),
                inner: Box::new(inner),
            };
        } else {
            self.output_format = self.get_output_format(&param_str).map_err(|m| self.err_tok(m, start))?;
        }
        self.recalculate_auto_escaping_field();
        let children = self.MixedContentElements()?;
        let end = self.consume(END_OUTPUTFORMAT)?;
        self.output_format = last_output_format;
        self.recalculate_auto_escaping_field();
        Ok(Element::new(ElementKind::OutputFormatBlock { param }, loc_tt(self.tok(start), self.tok(end)), children))
    }

    /// `Configuration.getOutputFormat(name)`; the error is the `ParseException` description FMParser makes of it.
    fn get_output_format(&self, name: &str) -> Result<OutputFormat, String> {
        if name.is_empty() {
            return Err("Invalid format name: 0-length format name".into());
        }
        if let Some(stripped) = name.strip_suffix('}') {
            let Some(open) = name.find('{') else {
                return Err(format!("Invalid format name: Missing opening '{{' in: {name}"));
            };
            let outer = self.markup_output_format_for_combined(&name[..open])?;
            let inner = self.markup_output_format_for_combined(&stripped[open + 1..])?;
            return Ok(OutputFormat::Combined { name: None, outer: Box::new(outer), inner: Box::new(inner) });
        }
        OutputFormat::standard(name).ok_or_else(|| {
            format!(
                "Unregistered output format name, {}. The output formats registered in the Configuration are: \
                 \"CSS\", \"HTML\", \"JSON\", \"JavaScript\", \"RTF\", \"XHTML\", \"XML\", \"plainText\", \"undefined\"",
                jquote(name)
            )
        })
    }

    fn markup_output_format_for_combined(&self, name: &str) -> Result<OutputFormat, String> {
        let of = self.get_output_format(name)?;
        if !of.is_markup() {
            return Err(format!(
                "Invalid format name: The \"{name}\" output format can't be used in ...{{...}} expression, because it's not a markup format."
            ));
        }
        Ok(of)
    }

    #[allow(non_snake_case)]
    fn AutoEsc(&mut self) -> R<Element> {
        let start = self.consume(AUTOESC)?;
        self.check_current_output_format_can_escape(start)?;
        let last = self.auto_escaping_policy;
        self.auto_escaping_policy = AutoEscapingPolicy::EnableIfSupported;
        self.recalculate_auto_escaping_field();
        let children = self.MixedContentElements()?;
        let end = self.consume(END_AUTOESC)?;
        self.auto_escaping_policy = last;
        self.recalculate_auto_escaping_field();
        Ok(Element::new(ElementKind::AutoEsc, loc_tt(self.tok(start), self.tok(end)), children))
    }

    #[allow(non_snake_case)]
    fn NoAutoEsc(&mut self) -> R<Element> {
        let start = self.consume(NOAUTOESC)?;
        let last = self.auto_escaping_policy;
        self.auto_escaping_policy = AutoEscapingPolicy::Disable;
        self.recalculate_auto_escaping_field();
        let children = self.MixedContentElements()?;
        let end = self.consume(END_NOAUTOESC)?;
        self.auto_escaping_policy = last;
        self.recalculate_auto_escaping_field();
        Ok(Element::new(ElementKind::NoAutoEsc, loc_tt(self.tok(start), self.tok(end)), children))
    }

    #[allow(non_snake_case)]
    fn LooseDirectiveEnd(&mut self) -> R<usize> {
        match self.ntk()? {
            DIRECTIVE_END => self.consume(DIRECTIVE_END),
            EMPTY_DIRECTIVE_END => self.consume(EMPTY_DIRECTIVE_END),
            _ => {
                self.la1(93);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn Setting(&mut self) -> R<Element> {
        let start = self.consume(SETTING)?;
        let key = self.consume(ID)?;
        self.consume(EQUALS)?;
        let value = self.Expression()?;
        let end = self.LooseDirectiveEnd()?;
        self.check_naming_convention(key)?;
        let k = self.tok(key).image.clone();
        if builtins::SETTING_NAMES.binary_search(&k.as_str()).is_err() {
            let mut sb = String::new();
            if builtins::CONFIGURATION_SETTING_NAMES.contains(&k.as_str()) {
                sb.push_str(
                    "The setting name is recognized, but changing this setting from inside a template isn't supported.",
                );
            } else {
                sb.push_str(&format!("Unknown setting name: {}. The allowed setting names are: ", jquote(&k)));
                let shown = match self.ts.naming_convention {
                    NamingConvention::AutoDetect => NamingConvention::Legacy,
                    nc => nc,
                };
                let names: Vec<&str> = builtins::SETTING_NAMES
                    .iter()
                    .copied()
                    .filter(|n| {
                        let nc = lexer::identifier_naming_convention(n);
                        if shown == NamingConvention::CamelCase {
                            nc != NamingConvention::Legacy
                        } else {
                            nc != NamingConvention::CamelCase
                        }
                    })
                    .collect();
                sb.push_str(&names.join(", "));
            }
            return Err(self.err_tok(sb, key));
        }
        Ok(Element::new(ElementKind::Setting { key: k, value }, loc_tt(self.tok(start), self.tok(end)), Vec::new()))
    }

    #[allow(non_snake_case)]
    fn FreemarkerDirective(&mut self) -> R<Element> {
        match self.ntk()? {
            IF => self.If(),
            LIST => self.List(),
            FOREACH => self.ForEach(),
            ASSIGN | GLOBALASSIGN | LOCALASSIGN => self.Assign(),
            _INCLUDE => self.Include(),
            IMPORT => self.Import(),
            FUNCTION | MACRO => self.Macro(),
            COMPRESS => self.Compress(),
            UNIFIED_CALL => self.UnifiedMacroTransform(),
            ITEMS => self.Items(),
            SEP => self.Sep(),
            CALL => self.Call(),
            COMMENT | TERSE_COMMENT => self.Comment(),
            NOPARSE => self.NoParse(),
            TRANSFORM => self.Transform(),
            SWITCH => self.Switch(),
            SETTING => self.Setting(),
            BREAK => self.Break(),
            CONTINUE => self.Continue(),
            RETURN | SIMPLE_RETURN => self.Return(),
            STOP | HALT => self.Stop(),
            FLUSH => self.Flush(),
            TRIM | LTRIM | RTRIM | NOTRIM => self.Trim(),
            SIMPLE_NESTED | NESTED => self.Nested(),
            ESCAPE => self.Escape(),
            NOESCAPE => self.NoEscape(),
            VISIT => self.Visit(),
            SIMPLE_RECURSE | RECURSE => self.Recurse(),
            FALLBACK => self.FallBack(),
            ATTEMPT => self.Attempt(),
            OUTPUTFORMAT => self.OutputFormat(),
            AUTOESC => self.AutoEsc(),
            NOAUTOESC => self.NoAutoEsc(),
            _ => {
                self.la1(94);
                self.fail()
            }
        }
    }

    #[allow(non_snake_case)]
    fn PCData(&mut self) -> R<Option<Element>> {
        let mut buf = String::new();
        let mut start = None;
        let mut prev: Option<usize> = None;
        let mut t;
        loop {
            t = match self.ntk()? {
                k @ (STATIC_TEXT_WS | STATIC_TEXT_NON_WS | STATIC_TEXT_FALSE_ALARM) => self.consume(k)?,
                _ => {
                    self.la1(95);
                    return self.fail();
                }
            };
            buf.push_str(&self.tok(t).image);
            if start.is_none() {
                start = Some(t);
            }
            if let Some(p) = prev {
                self.tokens[p].next = None;
            }
            prev = Some(t);
            match self.ntk()? {
                STATIC_TEXT_WS | STATIC_TEXT_NON_WS | STATIC_TEXT_FALSE_ALARM => {}
                _ => {
                    self.la1(96);
                    break;
                }
            }
        }
        if self.strip_text && self.mixed_content_nesting == 1 && !self.prevent_strippings {
            return Ok(None);
        }
        Ok(Some(Element::new(
            ElementKind::Text { text: buf, unparsed: false },
            loc_tt(self.tok(start.unwrap()), self.tok(t)),
            Vec::new(),
        )))
    }

    #[allow(non_snake_case)]
    fn WhitespaceText(&mut self) -> R<Option<Element>> {
        let t = self.consume(STATIC_TEXT_WS)?;
        if self.strip_text && self.mixed_content_nesting == 1 && !self.prevent_strippings {
            return Ok(None);
        }
        Ok(Some(Element::new(
            ElementKind::Text { text: self.tok(t).image.clone(), unparsed: false },
            loc_tt(self.tok(t), self.tok(t)),
            Vec::new(),
        )))
    }

    /// Returns the end token and the content.
    #[allow(non_snake_case)]
    fn UnparsedContent(&mut self, start: usize) -> R<(usize, String)> {
        let mut buf = String::new();
        let mut t;
        loop {
            t = match self.ntk()? {
                k @ (KEEP_GOING | MAYBE_END | TERSE_COMMENT_END | LONE_LESS_THAN_OR_DASH) => self.consume(k)?,
                _ => {
                    self.la1(97);
                    return self.fail();
                }
            };
            buf.push_str(&self.tok(t).image);
            match self.ntk()? {
                TERSE_COMMENT_END | MAYBE_END | KEEP_GOING | LONE_LESS_THAN_OR_DASH => {}
                _ => {
                    self.la1(98);
                    break;
                }
            }
        }
        let image = &self.tok(t).image;
        buf.truncate(buf.len() - image.len());
        if !image.ends_with(';') && self.template_language_version() >= 2_003_021 {
            return Err(self.err_tok(format!("Unclosed \"{}\"", self.tok(start).image), start));
        }
        Ok((t, buf))
    }

    /// `Template.normalizeTemplateLanguageVersion(incompatible_improvements)`.
    fn template_language_version(&self) -> u32 {
        let v = self.cfg.incompatible_improvements;
        if v < V_2_3_19 {
            V_2_3_0
        } else if v > 2_003_021 {
            2_003_021
        } else {
            v
        }
    }

    fn is_mixed_content_start(k: u16) -> bool {
        matches!(
            k,
            ATTEMPT
                | IF
                | LIST
                | ITEMS
                | SEP
                | FOREACH
                | SWITCH
                | ASSIGN
                | GLOBALASSIGN
                | LOCALASSIGN
                | _INCLUDE
                | IMPORT
                | FUNCTION
                | MACRO
                | TRANSFORM
                | VISIT
                | STOP
                | RETURN
                | CALL
                | SETTING
                | OUTPUTFORMAT
                | AUTOESC
                | NOAUTOESC
                | COMPRESS
                | COMMENT
                | TERSE_COMMENT
                | NOPARSE
                | BREAK
                | CONTINUE
                | SIMPLE_RETURN
                | HALT
                | FLUSH
                | TRIM
                | LTRIM
                | RTRIM
                | NOTRIM
                | SIMPLE_NESTED
                | NESTED
                | SIMPLE_RECURSE
                | RECURSE
                | FALLBACK
                | ESCAPE
                | NOESCAPE
                | UNIFIED_CALL
                | STATIC_TEXT_WS
                | STATIC_TEXT_NON_WS
                | STATIC_TEXT_FALSE_ALARM
                | DOLLAR_INTERPOLATION_OPENING
                | HASH_INTERPOLATION_OPENING
                | SQUARE_BRACKET_INTERPOLATION_OPENING
        )
    }

    #[allow(non_snake_case)]
    fn MixedContentElements(&mut self) -> R<Vec<Element>> {
        let mut children = Vec::new();
        self.mixed_content_nesting += 1;
        loop {
            if !Self::is_mixed_content_start(self.ntk()?) {
                self.la1(99);
                break;
            }
            let elem = match self.ntk()? {
                STATIC_TEXT_WS | STATIC_TEXT_NON_WS | STATIC_TEXT_FALSE_ALARM => self.PCData()?,
                DOLLAR_INTERPOLATION_OPENING | SQUARE_BRACKET_INTERPOLATION_OPENING => Some(self.StringOutput()?),
                HASH_INTERPOLATION_OPENING => Some(self.NumericalOutput()?),
                k if Self::is_mixed_content_start(k) => Some(self.FreemarkerDirective()?),
                _ => {
                    self.la1(100);
                    return self.fail();
                }
            };
            if let Some(e) = elem {
                children.push(e);
            }
        }
        self.mixed_content_nesting -= 1;
        Ok(children)
    }

    /// Returns `None` where the generated production returns null.
    #[allow(non_snake_case)]
    fn WhitespaceAndComments(&mut self) -> R<Option<Element>> {
        let mut nodes = Vec::new();
        let mut last_elem: Option<Loc>;
        loop {
            let elem = match self.ntk()? {
                STATIC_TEXT_WS => self.WhitespaceText()?,
                COMMENT | TERSE_COMMENT => Some(self.Comment()?),
                _ => {
                    self.la1(106);
                    return self.fail();
                }
            };
            if let Some(e) = elem {
                last_elem = Some(e.loc);
                nodes.push(e);
            } else {
                last_elem = None;
            }
            match self.ntk()? {
                COMMENT | TERSE_COMMENT | STATIC_TEXT_WS => {}
                _ => {
                    self.la1(107);
                    break;
                }
            }
        }
        if nodes.is_empty()
            || self.strip_whitespace
                && !self.prevent_strippings
                && nodes.len() == 1
                && matches!(nodes[0].kind, ElementKind::Text { .. })
        {
            return Ok(None);
        }
        let begin = nodes[0].loc;
        let end = last_elem.unwrap_or(begin);
        Ok(Some(Element::new(ElementKind::MixedContent, loc_ll(begin, end), nodes)))
    }

    #[allow(non_snake_case)]
    fn HeaderElement(&mut self) -> R<()> {
        if self.ntk()? == STATIC_TEXT_WS {
            self.consume(STATIC_TEXT_WS)?;
        } else {
            self.la1(108);
        }
        match self.ntk()? {
            TRIVIAL_FTL_HEADER => {
                self.consume(TRIVIAL_FTL_HEADER)?;
            }
            FTL_HEADER => {
                self.consume(FTL_HEADER)?;
                let mut auto_esc_requester = None;
                loop {
                    if self.ntk()? != ID {
                        self.la1(109);
                        break;
                    }
                    let key = self.consume(ID)?;
                    self.consume(EQUALS)?;
                    let exp = self.Expression()?;
                    self.check_naming_convention(key)?;
                    let ks = self.tok(key).image.clone();
                    let value = parse_time_eval(&exp).map_err(|cause| {
                        self.err_loc(
                            format!(
                                "Could not evaluate expression (on parse-time): {} \nUnderlying cause: {cause}",
                                exp.canonical_form()
                            ),
                            exp.loc,
                        )
                    })?;
                    // `vs = ((TemplateScalarModel) exp).getAsString()`: only a string literal expression is a
                    // scalar model itself.
                    let vs = match (&value, &exp.kind) {
                        (ParseTimeModel::String(_), ExprKind::String { value, .. }) => Some(value.clone()),
                        _ => None,
                    };
                    let lks = ks.to_ascii_lowercase();
                    if lks == "encoding" {
                        let Some(vs) = vs else {
                            return Err(self.err_loc(format!("Expected a string constant for \"{ks}\"."), exp.loc));
                        };
                        // `Template.WrongEncodingException`: the source was read in another charset than the one
                        // the template declares.
                        if let Some(enc) = &self.template_encoding {
                            if !enc.eq_ignore_ascii_case(&vs) {
                                return Err(Error::WrongEncoding(vs));
                            }
                        }
                        self.declared_encoding = Some(vs);
                    } else if lks == "strip_whitespace" || ks == "stripWhitespace" {
                        self.strip_whitespace = self.get_boolean(&exp, true)?;
                    } else if lks == "strip_text" || ks == "stripText" {
                        self.strip_text = self.get_boolean(&exp, true)?;
                    } else if lks == "strict_syntax" || ks == "strictSyntax" {
                        self.ts.strict_syntax_mode = self.get_boolean(&exp, true)?;
                    } else if lks == "auto_esc" || ks == "autoEsc" {
                        if self.get_boolean(&exp, false)? {
                            auto_esc_requester = Some(key);
                            self.auto_escaping_policy = AutoEscapingPolicy::EnableIfSupported;
                        } else {
                            self.auto_escaping_policy = AutoEscapingPolicy::Disable;
                        }
                        self.recalculate_auto_escaping_field();
                        self.template_auto_escaping = self.auto_escaping;
                    } else if lks == "output_format" || ks == "outputFormat" {
                        let Some(vs) = vs else {
                            return Err(self.err_loc(format!("Expected a string constant for \"{ks}\"."), exp.loc));
                        };
                        self.output_format = self.get_output_format(&vs).map_err(|m| self.err_loc(m, exp.loc))?;
                        self.recalculate_auto_escaping_field();
                        self.template_output_format = self.output_format.clone();
                        self.template_auto_escaping = self.auto_escaping;
                    } else if lks == "ns_prefixes" || ks == "nsPrefixes" {
                        let ParseTimeModel::Hash(entries) = value else {
                            return Err(self.err_loc("Expecting a hash of prefixes to namespace URI's.", exp.loc));
                        };
                        for (prefix, v) in entries {
                            let ParseTimeModel::String(uri) = v else {
                                return Err(self.err_loc("Non-string value in prefix to namespace hash.", exp.loc));
                            };
                            self.add_prefix_ns_mapping(prefix, uri).map_err(|m| self.err_loc(m, exp.loc))?;
                        }
                    } else if lks == "attributes" {
                        let ExprKind::Hash(entries) = &exp.kind else {
                            return Err(self.err_loc("Expecting a hash of attribute names to values.", exp.loc));
                        };
                        let ParseTimeModel::Hash(names) = &value else {
                            return Err(self.err_loc("Expecting a hash of attribute names to values.", exp.loc));
                        };
                        for ((name, _), (_, v)) in names.iter().zip(entries) {
                            match self.custom_attributes.iter_mut().find(|(n, _)| n == name) {
                                Some(a) => a.1 = v.clone(),
                                None => self.custom_attributes.push((name.clone(), v.clone())),
                            }
                        }
                    } else {
                        let correct_name = match ks.as_str() {
                            "charset" => Some("encoding"),
                            "xmlns" => Some(if self.ts.naming_convention == NamingConvention::CamelCase {
                                "nsPrefixes"
                            } else {
                                "ns_prefixes"
                            }),
                            "auto_escape" | "auto_escaping" | "autoesc" => Some("auto_esc"),
                            "autoEscape" | "autoEscaping" => Some("autoEsc"),
                            _ => None,
                        };
                        return Err(self.err_tok(
                            format!(
                                "Unknown FTL header parameter: {ks}{}",
                                correct_name.map(|c| format!(". You may meant: {c}")).unwrap_or_default()
                            ),
                            key,
                        ));
                    }
                }
                if let Some(k) = auto_esc_requester {
                    self.check_current_output_format_can_escape(k)?;
                }
                self.LooseDirectiveEnd()?;
            }
            _ => {
                self.la1(110);
                return self.fail();
            }
        }
        Ok(())
    }

    /// `Template.addPrefixNSMapping`.
    fn add_prefix_ns_mapping(&mut self, prefix: String, uri: String) -> Result<(), String> {
        if uri.is_empty() {
            return Err("Cannot map empty string URI".into());
        }
        if prefix.is_empty() {
            return Err("Cannot map empty string prefix".into());
        }
        if prefix == "N" {
            return Err("The prefix: N cannot be registered, it's reserved for special internal use.".into());
        }
        if self.ns_prefixes.iter().any(|(p, _)| *p == prefix) {
            return Err(format!("The prefix: '{prefix}' was repeated. This is illegal."));
        }
        if self.ns_prefixes.iter().any(|(_, u)| *u == uri) {
            return Err(format!("The namespace URI: {uri} cannot be mapped to 2 different prefixes."));
        }
        if prefix == "D" {
            self.default_ns = Some(uri);
        } else {
            self.ns_prefixes.push((prefix, uri));
        }
        Ok(())
    }

    #[allow(non_snake_case)]
    fn StaticTextAndInterpolations(&mut self) -> R<Vec<StringPart>> {
        let mut parts = Vec::new();
        let mut collector: Option<String> = None;
        loop {
            match self.ntk()? {
                STATIC_TEXT_WS
                | STATIC_TEXT_NON_WS
                | STATIC_TEXT_FALSE_ALARM
                | DOLLAR_INTERPOLATION_OPENING
                | HASH_INTERPOLATION_OPENING
                | SQUARE_BRACKET_INTERPOLATION_OPENING => {}
                _ => {
                    self.la1(113);
                    break;
                }
            }
            match self.ntk()? {
                STATIC_TEXT_WS | STATIC_TEXT_NON_WS | STATIC_TEXT_FALSE_ALARM => {
                    let t = match self.ntk()? {
                        k @ (STATIC_TEXT_WS | STATIC_TEXT_NON_WS | STATIC_TEXT_FALSE_ALARM) => self.consume(k)?,
                        _ => {
                            self.la1(114);
                            return self.fail();
                        }
                    };
                    let s = &self.tokens[t].image;
                    if !s.is_empty() {
                        collector.get_or_insert_with(String::new).push_str(s);
                    }
                }
                DOLLAR_INTERPOLATION_OPENING | HASH_INTERPOLATION_OPENING | SQUARE_BRACKET_INTERPOLATION_OPENING => {
                    let interpolation = if self.jj_2(15, MAX_LA)? {
                        self.StringOutput()?
                    } else if self.jj_2(16, MAX_LA)? {
                        self.NumericalOutput()?
                    } else {
                        return self.fail();
                    };
                    if let Some(c) = &mut collector {
                        parts.push(StringPart::Text(std::mem::take(c)));
                    }
                    parts.push(StringPart::Interpolation(Box::new(interpolation)));
                }
                _ => {
                    self.la1(115);
                    return self.fail();
                }
            }
        }
        if let Some(c) = collector
            && !c.is_empty()
        {
            parts.push(StringPart::Text(c));
        }
        Ok(parts)
    }

    #[allow(non_snake_case)]
    fn Root(&mut self) -> R<Element> {
        if self.jj_2(17, MAX_LA)? {
            self.HeaderElement()?;
        }
        let children = self.MixedContentElements()?;
        self.consume(EOF)?;
        let root = as_single_element(children);
        if !self.prevent_strippings {
            return crate::cleanup::post_parse_cleanup(root, self.strip_whitespace).map_err(Error::Parse);
        }
        Ok(root)
    }
}

fn ident_param(e: Expr) -> (String, Loc) {
    match e.kind {
        ExprKind::Identifier(n) => (n, e.loc),
        _ => unreachable!(),
    }
}

/// `TemplateElements.asSingleElement()`.
pub(crate) fn as_single_element(mut children: Vec<Element>) -> Element {
    match children.len() {
        0 => Element::new(ElementKind::Text { text: String::new(), unparsed: false }, Loc::default(), Vec::new()),
        1 => children.pop().unwrap(),
        _ => {
            let loc = loc_ll(children[0].loc, children.last().unwrap().loc);
            Element::new(ElementKind::MixedContent, loc, children)
        }
    }
}

/// `Dot.onlyHasIdentifiers()`.
fn dot_only_has_identifiers(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Identifier(_) => true,
        ExprKind::Dot { target, .. } => dot_only_has_identifiers(target),
        _ => false,
    }
}

/// `getFormatFromStdFileExt()`: `.ftlh` and `.ftlx`.
fn format_from_std_file_ext(source_name: Option<&str>) -> Option<OutputFormat> {
    let name: Vec<char> = source_name?.chars().collect();
    let ln = name.len();
    if ln < 5 || name[ln - 5] != '.' {
        return None;
    }
    if !matches!(name[ln - 4], 'f' | 'F') || !matches!(name[ln - 3], 't' | 'T') || !matches!(name[ln - 2], 'l' | 'L') {
        return None;
    }
    match name[ln - 1] {
        'h' | 'H' => Some(OutputFormat::Html),
        'x' | 'X' => Some(OutputFormat::Xml),
        _ => None,
    }
}

/// `StringUtil.getYesNo`; `None` where it throws.
fn get_yes_no(s: &str) -> Option<bool> {
    let s = get_yes_no_subject(s).to_ascii_lowercase();
    match s.as_str() {
        "n" | "no" | "f" | "false" => Some(false),
        "y" | "yes" | "t" | "true" => Some(true),
        _ => None,
    }
}

/// The string `getYesNo` judges: a leading quotation mark strips the first and last character.
fn get_yes_no_subject(s: &str) -> String {
    if s.starts_with('"') {
        let chars: Vec<char> = s.chars().collect();
        chars[1..chars.len().saturating_sub(1).max(1)].iter().collect()
    } else {
        s.to_string()
    }
}

/// `Integer.parseInt`.
fn java_parse_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
}

/// `StringUtil.FTLStringLiteralDec`; the error is the `ParseException` description.
pub fn ftl_string_literal_dec(s: &str) -> Result<String, String> {
    let chars: Vec<char> = s.chars().collect();
    if !chars.contains(&'\\') {
        return Ok(s.to_string());
    }
    let lidx = chars.len() - 1;
    let mut buf = String::with_capacity(s.len());
    let mut idx = chars.iter().position(|&c| c == '\\').unwrap();
    let mut bidx = 0;
    loop {
        buf.extend(&chars[bidx..idx]);
        if idx >= lidx {
            return Err("The last character of string literal is backslash".into());
        }
        let c = chars[idx + 1];
        match c {
            '"' | '\'' | '\\' | '{' | '=' => {
                buf.push(c);
                bidx = idx + 2;
            }
            'n' => {
                buf.push('\n');
                bidx = idx + 2;
            }
            'r' => {
                buf.push('\r');
                bidx = idx + 2;
            }
            't' => {
                buf.push('\t');
                bidx = idx + 2;
            }
            'f' => {
                buf.push('\u{c}');
                bidx = idx + 2;
            }
            'b' => {
                buf.push('\u{8}');
                bidx = idx + 2;
            }
            'g' => {
                buf.push('>');
                bidx = idx + 2;
            }
            'l' => {
                buf.push('<');
                bidx = idx + 2;
            }
            'a' => {
                buf.push('&');
                bidx = idx + 2;
            }
            'x' => {
                idx += 2;
                let x = idx;
                let mut y: u32 = 0;
                let z = if lidx > idx + 3 { idx + 3 } else { lidx };
                while idx <= z {
                    let Some(d) = chars[idx].to_digit(16) else { break };
                    y = (y << 4) + d;
                    idx += 1;
                }
                if x < idx {
                    buf.push(char::from_u32(y).unwrap_or('\u{fffd}'));
                } else {
                    return Err("Invalid \\x escape in a string literal".into());
                }
                bidx = idx;
            }
            c => return Err(format!("Invalid escape sequence (\\{c}) in a string literal")),
        }
        match chars[bidx..].iter().position(|&c| c == '\\') {
            Some(p) => idx = bidx + p,
            None => break,
        }
    }
    buf.extend(&chars[bidx..]);
    Ok(buf)
}

/// `EscapeBlock.doEscape`: `escaped` cloned with the identifier `variable` replaced by `replacement`.
fn replace_identifier(escaped: &Expr, variable: &str, replacement: &Expr) -> Result<Expr, ParseError> {
    use ExprKind::*;
    let r = |e: &Expr| replace_identifier(e, variable, replacement);
    let rb = |e: &Expr| replace_identifier(e, variable, replacement).map(Box::new);
    let kind = match &escaped.kind {
        Identifier(name) if name == variable => return Ok(replacement.clone()),
        Lambda { params, parenthesized, body } => {
            if params.iter().any(|(p, _)| p == variable) {
                return Err(ParseError::new(
                    format!(
                        "Escape placeholder ({variable}) can't be used in the parameter list of a lambda expressions."
                    ),
                    escaped.loc,
                ));
            }
            Lambda { params: params.clone(), parenthesized: *parenthesized, body: rb(body)? }
        }
        List(items) => List(items.iter().map(r).collect::<Result<_, _>>()?),
        Hash(entries) => Hash(entries.iter().map(|(k, v)| Ok((r(k)?, r(v)?))).collect::<Result<_, ParseError>>()?),
        Parenthetical(e) => Parenthetical(rb(e)?),
        Not(e) => Not(rb(e)?),
        UnaryPlusMinus { exp, minus } => UnaryPlusMinus { exp: rb(exp)?, minus: *minus },
        AddConcat(l, rr) => AddConcat(rb(l)?, rb(rr)?),
        Arithmetic { lhs, rhs, op } => Arithmetic { lhs: rb(lhs)?, rhs: rb(rhs)?, op: *op },
        Comparison { lhs, rhs, op } => Comparison { lhs: rb(lhs)?, rhs: rb(rhs)?, op: op.clone() },
        Range { lhs, rhs, end } => Range { lhs: rb(lhs)?, rhs: rhs.as_deref().map(rb).transpose()?, end: *end },
        And(l, rr) => And(rb(l)?, rb(rr)?),
        Or(l, rr) => Or(rb(l)?, rb(rr)?),
        Dot { target, key } => Dot { target: rb(target)?, key: key.clone() },
        DynamicKey { target, key } => DynamicKey { target: rb(target)?, key: rb(key)? },
        MethodCall { target, args } => {
            MethodCall { target: rb(target)?, args: args.iter().map(r).collect::<Result<_, _>>()? }
        }
        BuiltIn(bi) => {
            let mut c = (**bi).clone();
            c.target = r(&bi.target)?;
            if let Some(args) = &bi.args {
                c.args = Some(args.iter().map(r).collect::<Result<_, _>>()?);
            }
            BuiltIn(Box::new(c))
        }
        DefaultTo { lhs, rhs } => DefaultTo { lhs: rb(lhs)?, rhs: rhs.as_deref().map(rb).transpose()? },
        Exists(e) => Exists(rb(e)?),
        k => k.clone(),
    };
    Ok(Expr { kind, loc: escaped.loc })
}

/// A value `Expression.eval(null)` gives at parse time.
#[derive(Debug, Clone)]
pub(crate) enum ParseTimeModel {
    String(String),
    Boolean(bool),
    Number,
    /// A sequence, with its `TemplateModel` class as `ClassUtil.getShortClassName` abbreviates it.
    Sequence(&'static str),
    /// Keys in order, as a hash literal's `keys()` iterates them.
    Hash(Vec<(String, ParseTimeModel)>),
    /// Anything else (a special variable's value).
    Other,
}

impl ParseTimeModel {
    /// `ClassUtil.getFTLTypeDescription`.
    fn ftl_type(&self) -> String {
        match self {
            ParseTimeModel::String(_) => "string (wrapper: f.t.SimpleScalar)".into(),
            ParseTimeModel::Boolean(true) => "boolean (wrapper: f.t.TrueTemplateBooleanModel)".into(),
            ParseTimeModel::Boolean(false) => "boolean (wrapper: f.t.FalseTemplateBooleanModel)".into(),
            ParseTimeModel::Number => "number (wrapper: f.t.SimpleNumber)".into(),
            ParseTimeModel::Sequence(class) => format!("sequence (wrapper: {class})"),
            ParseTimeModel::Hash(_) => "extended_hash (wrapper: f.c.HashLiteral$SequenceHash)".into(),
            ParseTimeModel::Other => "Null".into(),
        }
    }
}

/// The first variable `eval(null)` would read, in evaluation order.
fn first_variable(exp: &Expr) -> Option<&str> {
    use ExprKind::*;
    match &exp.kind {
        Identifier(name) => Some(name),
        String { .. } | Number(_) | Boolean(_) | BuiltinVariable { .. } | Lambda { .. } => None,
        List(items) => items.iter().find_map(first_variable),
        Hash(entries) => entries.iter().find_map(|(k, v)| first_variable(k).or_else(|| first_variable(v))),
        Parenthetical(e) | Not(e) | Exists(e) => first_variable(e),
        UnaryPlusMinus { exp, .. } => first_variable(exp),
        AddConcat(l, r) | And(l, r) | Or(l, r) => first_variable(l).or_else(|| first_variable(r)),
        Arithmetic { lhs, rhs, .. } | Comparison { lhs, rhs, .. } => {
            first_variable(lhs).or_else(|| first_variable(rhs))
        }
        Range { lhs, rhs, .. } => first_variable(lhs).or_else(|| rhs.as_deref().and_then(first_variable)),
        Dot { target, .. } => first_variable(target),
        DynamicKey { target, key } => first_variable(target).or_else(|| first_variable(key)),
        MethodCall { target, args } => first_variable(target).or_else(|| args.iter().find_map(first_variable)),
        BuiltIn(bi) => first_variable(&bi.target),
        DefaultTo { lhs, rhs } => first_variable(lhs).or_else(|| rhs.as_deref().and_then(first_variable)),
    }
}

/// `exp.eval(null)` for what a template evaluates at parse time (`#ftl` parameters, `#outputformat`): literals and
/// operators over them evaluate; reading a variable fails as FreeMarker fails without an environment. The error is
/// the exception's `toString()`.
pub(crate) fn parse_time_eval(exp: &Expr) -> Result<ParseTimeModel, String> {
    use ExprKind::*;
    if let Some(var) = first_variable(exp) {
        return Err(format!(
            "freemarker.core._MiscTemplateException: Variables are not available (certainly you are in a parse-time \
             executed directive). The name of the variable you tried to read: {var}"
        ));
    }
    Ok(match &exp.kind {
        String { value, dynamic: None } => ParseTimeModel::String(value.clone()),
        Boolean(b) => ParseTimeModel::Boolean(*b),
        Number(_) | UnaryPlusMinus { .. } | Arithmetic { .. } => ParseTimeModel::Number,
        List(items) => {
            for i in items {
                parse_time_eval(i)?;
            }
            ParseTimeModel::Sequence("f.t.SimpleSequence")
        }
        Range { rhs, .. } => ParseTimeModel::Sequence(if rhs.is_some() {
            "f.c.BoundedRangeModel"
        } else {
            "f.c.NonListableRightUnboundedRangeModel"
        }),
        Hash(entries) => {
            let mut out: Vec<(std::string::String, ParseTimeModel)> = Vec::new();
            for (k, v) in entries {
                let ParseTimeModel::String(k) = parse_time_eval(k)? else {
                    return Err("freemarker.core.NonStringException".into());
                };
                let v = parse_time_eval(v)?;
                match out.iter_mut().find(|(n, _)| *n == k) {
                    Some(e) => e.1 = v,
                    None => out.push((k, v)),
                }
            }
            ParseTimeModel::Hash(out)
        }
        Parenthetical(e) => parse_time_eval(e)?,
        AddConcat(l, r) => match (parse_time_eval(l)?, parse_time_eval(r)?) {
            (ParseTimeModel::Number, ParseTimeModel::Number) => ParseTimeModel::Number,
            (ParseTimeModel::String(a), ParseTimeModel::String(b)) => ParseTimeModel::String(a + &b),
            (ParseTimeModel::String(a), ParseTimeModel::Boolean(b)) => {
                ParseTimeModel::String(a + if b { "true" } else { "false" })
            }
            (ParseTimeModel::Boolean(a), ParseTimeModel::String(b)) => {
                ParseTimeModel::String((if a { "true" } else { "false" }).to_string() + &b)
            }
            (ParseTimeModel::Sequence(_), ParseTimeModel::Sequence(_)) => {
                ParseTimeModel::Sequence("f.c.AddConcatExpression$ConcatenatedSequence")
            }
            (ParseTimeModel::Hash(mut a), ParseTimeModel::Hash(b)) => {
                for (k, v) in b {
                    match a.iter_mut().find(|(n, _)| *n == k) {
                        Some(e) => e.1 = v,
                        None => a.push((k, v)),
                    }
                }
                ParseTimeModel::Hash(a)
            }
            _ => ParseTimeModel::Other,
        },
        Not(_) | And(..) | Or(..) | Comparison { .. } | Exists(_) => match parse_time_eval_bool(exp) {
            Some(b) => ParseTimeModel::Boolean(b),
            None => ParseTimeModel::Other,
        },
        _ => ParseTimeModel::Other,
    })
}

fn parse_time_eval_bool(exp: &Expr) -> Option<bool> {
    use ExprKind::*;
    match &exp.kind {
        Boolean(b) => Some(*b),
        Parenthetical(e) => parse_time_eval_bool(e),
        Not(e) => parse_time_eval_bool(e).map(|b| !b),
        And(l, r) => Some(parse_time_eval_bool(l)? && parse_time_eval_bool(r)?),
        Or(l, r) => Some(parse_time_eval_bool(l)? || parse_time_eval_bool(r)?),
        _ => None,
    }
}

/// `BuiltinVariable`'s constructor message for an unknown name.
fn unknown_builtin_variable_message(name: &str, naming_convention: NamingConvention) -> String {
    let mut sb = format!("Unknown special variable name: {}.", jquote(name));
    let correct = match name {
        "auto_escape" | "auto_escaping" | "autoesc" => Some("auto_esc"),
        "autoEscape" | "autoEscaping" => Some("autoEsc"),
        _ => None,
    };
    if let Some(c) = correct {
        sb.push_str(&format!(" You may meant: {}.", jquote(c)));
    }
    sb.push_str("\nThe allowed special variable names are: ");
    let shown = match naming_convention {
        NamingConvention::AutoDetect => NamingConvention::Legacy,
        nc => nc,
    };
    let names: Vec<&str> = builtins::SPEC_VAR_NAMES
        .iter()
        .copied()
        .filter(|n| {
            let nc = lexer::identifier_naming_convention(n);
            if shown == NamingConvention::CamelCase {
                nc != NamingConvention::Legacy
            } else {
                nc != NamingConvention::CamelCase
            }
        })
        .collect();
    sb.push_str(&names.join(", "));
    sb
}

/// `BuiltIn.newBuiltIn`'s message for an unknown name.
fn unknown_builtin_message(key: &str, naming_convention: NamingConvention) -> String {
    let mut buf = format!(
        "Unknown built-in: {}. Help (latest version): https://freemarker.apache.org/docs/ref_builtins.html; you're \
         using FreeMarker {}.\nThe alphabetical list of built-ins:",
        jquote(key),
        lexer::VERSION
    );
    let shown = match naming_convention {
        NamingConvention::AutoDetect => NamingConvention::Legacy,
        nc => nc,
    };
    let mut first = true;
    let mut last_letter = '\0';
    for (name, _, _) in builtins::BUILT_INS.iter() {
        let nc = lexer::identifier_naming_convention(name);
        let shown_here = if shown == NamingConvention::CamelCase {
            nc != NamingConvention::Legacy
        } else {
            nc != NamingConvention::CamelCase
        };
        if shown_here {
            if first {
                first = false;
            } else {
                buf.push_str(", ");
            }
            let fc = name.chars().next().unwrap();
            if fc != last_letter {
                last_letter = fc;
                buf.push('\n');
            }
            buf.push_str(name);
        }
    }
    buf
}
