//! The token manager JavaCC generates from `FTL.jj` (`FMParserTokenManager`): its lexical states, its longest-match
//! rules (ties go to the rule declared first, i.e. the lower token kind), its `SKIP` rules, the rule actions and the
//! `TOKEN_MGR_DECLS` methods they call (tag syntax and naming convention detection, interpolation nesting,
//! `#noparse`), and the `TokenMgrError`s it raises.
//!
//! The input is read as Java reads it, as UTF-16 code units through JavaCC's `SimpleCharStream`, so lines and
//! columns (tab size 8, `ParserConfiguration.getTabSize()`'s default) count as FreeMarker counts them. The rules are
//! matched by a small NFA over code units ([`nfa`]): the grammar's regular expressions are written below as in
//! `FTL.jj`. (The `regex` crates match UTF-8 and Unicode scalar values; JavaCC matches UTF-16 units one by one, and
//! where the first unmatched unit sits is part of its error message.)

use std::sync::OnceLock;

use crate::jj::*;

/// Lexical states (`FMParserConstants`).
pub const DEFAULT: usize = 0;
pub const NO_DIRECTIVE: usize = 1;
pub const FM_EXPRESSION: usize = 2;
pub const IN_PAREN: usize = 3;
pub const NAMED_PARAMETER_EXPRESSION: usize = 4;
pub const EXPRESSION_COMMENT: usize = 5;
pub const NO_SPACE_EXPRESSION: usize = 6;
pub const NO_PARSE: usize = 7;

/// `Configuration.*_NAMING_CONVENTION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamingConvention {
    AutoDetect,
    Legacy,
    CamelCase,
}

/// `Configuration.*_INTERPOLATION_SYNTAX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationSyntax {
    Legacy,
    Dollar,
    SquareBracket,
}

/// `_VersionInts`.
pub const V_2_3_0: u32 = 2_003_000;
pub const V_2_3_19: u32 = 2_003_019;
pub const V_2_3_20: u32 = 2_003_020;
pub const V_2_3_24: u32 = 2_003_024;
pub const V_2_3_28: u32 = 2_003_028;
pub const V_2_3_31: u32 = 2_003_031;

/// `Configuration.getVersion()`.
pub const VERSION: &str = "2.3.32";

/// A token (`freemarker.core.Token`). `next` is the parser's token chain.
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: u16,
    pub image: String,
    pub begin_line: i32,
    pub begin_column: i32,
    pub end_line: i32,
    pub end_column: i32,
    pub next: Option<usize>,
}

/// `TokenMgrError`: `detail` is its message without location; the positions are the ones
/// `TokenMgrError.toParseException` passes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenMgrError {
    pub detail: String,
    pub line: i32,
    pub column: i32,
    pub end_line: i32,
    pub end_column: i32,
}

/// JavaCC's `SimpleCharStream` over the whole input: code units and the line and column `UpdateLineColumn`
/// computed for each, plus the read position (`bufpos`) and the start of the current token.
struct CharStream {
    buf: Vec<u16>,
    line: Vec<i32>,
    column: Vec<i32>,
    /// Index of the last unit read; -1 before the first.
    bufpos: isize,
    token_begin: isize,
}

impl CharStream {
    fn new(src: &str, tab_size: i32, line: i32, column: i32) -> CharStream {
        let buf: Vec<u16> = src.encode_utf16().collect();
        let mut lines = Vec::with_capacity(buf.len());
        let mut columns = Vec::with_capacity(buf.len());
        let (mut line, mut column) = (line, column - 1);
        let (mut prev_cr, mut prev_lf) = (false, false);
        for &c in &buf {
            column += 1;
            if prev_lf {
                prev_lf = false;
                column = 1;
                line += 1;
            } else if prev_cr {
                prev_cr = false;
                if c == b'\n' as u16 {
                    prev_lf = true;
                } else {
                    column = 1;
                    line += 1;
                }
            }
            match c {
                0x0d => prev_cr = true,
                0x0a => prev_lf = true,
                0x09 => {
                    column -= 1;
                    column += tab_size - (column % tab_size);
                }
                _ => {}
            }
            lines.push(line);
            columns.push(column);
        }
        CharStream { buf, line: lines, column: columns, bufpos: -1, token_begin: -1 }
    }

    fn at_eof(&self) -> bool {
        self.bufpos + 1 >= self.buf.len() as isize
    }

    /// `readChar`; `None` at the end of the input (the `IOException`, with `bufpos` left on the last unit).
    fn read_char(&mut self) -> Option<u16> {
        if self.at_eof() {
            return None;
        }
        self.bufpos += 1;
        Some(self.buf[self.bufpos as usize])
    }

    fn backup(&mut self, n: usize) {
        self.bufpos -= n as isize;
    }

    fn pos(&self, i: isize) -> (i32, i32) {
        if i < 0 || i as usize >= self.buf.len() { (0, 0) } else { (self.line[i as usize], self.column[i as usize]) }
    }

    fn image(&self, from: isize, to_inclusive: isize) -> String {
        if to_inclusive < from {
            return String::new();
        }
        String::from_utf16_lossy(&self.buf[from as usize..=to_inclusive as usize])
    }
}

/// The token manager. Its public fields are the ones `FMParser` reads and sets.
pub struct Lexer {
    input: CharStream,
    pub cur_lex_state: usize,
    noparse_tag: String,
    post_interpolation_lex_state: Option<usize>,
    curly_bracket_nesting: i32,
    parenthesis_nesting: i32,
    bracket_nesting: i32,
    in_ftl_header: bool,
    pub strict_syntax_mode: bool,
    pub squ_brac_tag_syntax: bool,
    pub autodetect_tag_syntax: bool,
    pub tag_syntax_established: bool,
    pub in_invocation: bool,
    pub interpolation_syntax: InterpolationSyntax,
    pub initial_naming_convention: NamingConvention,
    pub naming_convention: NamingConvention,
    /// Image and position of `namingConventionEstabilisher`.
    pub naming_convention_estabilisher: Option<(String, i32, i32)>,
    pub incompatible_improvements: u32,
}

const PLANNED_DIRECTIVE_HINT: &str = "(If you have seen this directive in use elsewhere, this was a planned directive, so maybe you need to upgrade FreeMarker.)";

/// `_CoreAPI.ALL_BUILT_IN_DIRECTIVE_NAMES`.
pub const ALL_BUILT_IN_DIRECTIVE_NAMES: [&str; 53] = [
    "assign",
    "attempt",
    "autoEsc",
    "autoesc",
    "break",
    "call",
    "case",
    "comment",
    "compress",
    "continue",
    "default",
    "else",
    "elseIf",
    "elseif",
    "escape",
    "fallback",
    "flush",
    "forEach",
    "foreach",
    "ftl",
    "function",
    "global",
    "if",
    "import",
    "include",
    "items",
    "list",
    "local",
    "lt",
    "macro",
    "nested",
    "noAutoEsc",
    "noEscape",
    "noParse",
    "noautoesc",
    "noescape",
    "noparse",
    "nt",
    "outputFormat",
    "outputformat",
    "recover",
    "recurse",
    "return",
    "rt",
    "sep",
    "setting",
    "stop",
    "switch",
    "t",
    "transform",
    "visit",
    "list",
    "if",
];

/// `_CoreStringUtils.getIdentifierNamingConvention`.
pub fn identifier_naming_convention(name: &str) -> NamingConvention {
    for c in name.chars() {
        if c == '_' {
            return NamingConvention::Legacy;
        }
        if c.is_ascii_uppercase() {
            return NamingConvention::CamelCase;
        }
    }
    NamingConvention::AutoDetect
}

/// `StringUtil.jQuote`.
pub fn jquote(s: &str) -> String {
    let mut b = String::with_capacity(s.len() + 2);
    b.push('"');
    for c in s.chars() {
        match c {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            '\u{8}' => b.push_str("\\b"),
            '\u{c}' => b.push_str("\\f"),
            c if (c as u32) < 0x20 => b.push_str(&format!("\\u{:04X}", c as u32)),
            c => b.push(c),
        }
    }
    b.push('"');
    b
}

/// `TokenMgrError.addEscapes`.
fn add_escapes(s: &[u16]) -> String {
    let mut r = String::new();
    for &c in s {
        match c {
            0 => {}
            0x08 => r.push_str("\\b"),
            0x09 => r.push_str("\\t"),
            0x0a => r.push_str("\\n"),
            0x0c => r.push_str("\\f"),
            0x0d => r.push_str("\\r"),
            0x22 => r.push_str("\\\""),
            0x27 => r.push_str("\\'"),
            0x5c => r.push_str("\\\\"),
            c if !(0x20..=0x7e).contains(&c) => r.push_str(&format!("\\u{:04x}", c)),
            c => r.push(c as u8 as char),
        }
    }
    r
}

/// Java's `Character.isWhitespace` for a UTF-16 unit.
fn java_is_whitespace(c: u16) -> bool {
    match c {
        0x09..=0x0d | 0x1c..=0x1f => true,
        0x00a0 | 0x2007 | 0x202f => false,
        _ => char::from_u32(c as u32).is_some_and(|ch| {
            matches!(ch, ' ' | '\u{1680}' | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{205f}' | '\u{3000}')
        }),
    }
}

/// `Character.isLetter` on the first char of a token image.
pub fn java_is_letter(c: char) -> bool {
    c.is_alphabetic()
        && !matches!(c, '\u{2160}'..='\u{2188}' | '\u{24b6}'..='\u{24e9}' | '\u{3007}' | '\u{3021}'..='\u{3029}' | '\u{3038}'..='\u{303a}' | '\u{0345}')
}

/// The outcome of matching the rules of a lexical state at the read position.
enum Scan {
    /// The longest match: its length in units and its kind.
    Match(usize, u16),
    /// No rule matched. `read` units were read, the last one being the one that left no rule alive (`killer`), or
    /// the input ended (`killer == None`).
    NoMatch { read: usize, killer: Option<u16> },
}

impl Lexer {
    pub fn new(src: &str, tab_size: i32) -> Lexer {
        Lexer::new_at(src, tab_size, 1, 1)
    }

    /// A token manager whose first unit sits at `line`:`column` (string literal interpolations are parsed by a
    /// nested parser started at the literal's position).
    pub fn new_at(src: &str, tab_size: i32, line: i32, column: i32) -> Lexer {
        Lexer {
            input: CharStream::new(src, tab_size, line, column),
            cur_lex_state: DEFAULT,
            noparse_tag: String::new(),
            post_interpolation_lex_state: None,
            curly_bracket_nesting: 0,
            parenthesis_nesting: 0,
            bracket_nesting: 0,
            in_ftl_header: false,
            strict_syntax_mode: true,
            squ_brac_tag_syntax: false,
            autodetect_tag_syntax: false,
            tag_syntax_established: false,
            in_invocation: false,
            interpolation_syntax: InterpolationSyntax::Legacy,
            initial_naming_convention: NamingConvention::AutoDetect,
            naming_convention: NamingConvention::AutoDetect,
            naming_convention_estabilisher: None,
            incompatible_improvements: V_2_3_0,
        }
    }

    #[allow(non_snake_case)]
    pub fn SwitchTo(&mut self, state: usize) {
        self.cur_lex_state = state;
    }

    fn scan(&self, start: usize) -> Scan {
        let nfa = &nfa::states()[self.cur_lex_state];
        let buf = &self.input.buf[start..];
        let mut sim = nfa::Sim::new(nfa);
        let mut best: Option<(usize, u16)> = None;
        let mut i = 0;
        loop {
            if i == buf.len() {
                return match best {
                    Some((len, kind)) => Scan::Match(len, kind),
                    None => Scan::NoMatch { read: i, killer: None },
                };
            }
            let alive = sim.step(nfa, buf[i]);
            i += 1;
            if !alive {
                return match best {
                    Some((len, kind)) => Scan::Match(len, kind),
                    None => Scan::NoMatch { read: i, killer: Some(buf[i - 1]) },
                };
            }
            if let Some(kind) = sim.accepted(nfa) {
                best = Some((i, kind));
            }
        }
    }

    /// `getNextToken`.
    pub fn next_token(&mut self) -> Result<Token, TokenMgrError> {
        loop {
            if self.input.at_eof() {
                // BeginToken's IOException: the EOF token sits on the last unit read.
                let (line, column) = self.input.pos(self.input.bufpos);
                return Ok(Token {
                    kind: EOF,
                    image: String::new(),
                    begin_line: line,
                    begin_column: column,
                    end_line: line,
                    end_column: column,
                    next: None,
                });
            }
            let start = (self.input.bufpos + 1) as usize;
            self.input.token_begin = start as isize;
            match self.scan(start) {
                Scan::Match(len, kind) => {
                    self.input.bufpos = (start + len - 1) as isize;
                    let (begin_line, begin_column) = self.input.pos(start as isize);
                    let (end_line, end_column) = self.input.pos(self.input.bufpos);
                    if (85..=91).contains(&kind) {
                        self.skip_action(kind);
                        continue;
                    }
                    let mut tok = Token {
                        kind,
                        image: self.input.image(start as isize, self.input.bufpos),
                        begin_line,
                        begin_column,
                        end_line,
                        end_column,
                        next: None,
                    };
                    self.token_action(&mut tok)?;
                    match kind {
                        TERMINATING_WHITESPACE | TERMINATING_EXCLAM => self.cur_lex_state = FM_EXPRESSION,
                        _ => {}
                    }
                    return Ok(tok);
                }
                Scan::NoMatch { read, killer } => {
                    let units = &self.input.buf[start..start + read];
                    return Err(match killer {
                        Some(c) => {
                            let (line, column) = self.input.pos((start + read - 1) as isize);
                            let after = add_escapes(&units[..read - 1]);
                            TokenMgrError {
                                detail: format!(
                                    "Lexical error: encountered \"{}\" ({}), after \"{}\".",
                                    add_escapes(&[c]),
                                    c,
                                    after
                                ),
                                line,
                                column,
                                end_line: line,
                                end_column: column,
                            }
                        }
                        None => {
                            let last = units[read - 1];
                            let (mut line, mut column) = self.input.pos((start + read - 1) as isize);
                            if last == b'\n' as u16 || last == b'\r' as u16 {
                                line += 1;
                                column = 0;
                            } else {
                                column += 1;
                            }
                            let after = if read <= 1 { String::new() } else { add_escapes(units) };
                            TokenMgrError {
                                detail: format!("Lexical error: encountered <EOF> after \"{}\".", after),
                                line,
                                column,
                                end_line: line,
                                end_column: column,
                            }
                        }
                    });
                }
            }
        }
    }

    fn error_at(&self, detail: String, tok: &Token) -> TokenMgrError {
        TokenMgrError {
            detail,
            line: tok.begin_line,
            column: tok.begin_column,
            end_line: tok.end_line,
            end_column: tok.end_column,
        }
    }

    fn skip_action(&mut self, kind: u16) {
        match kind {
            86 => self.cur_lex_state = EXPRESSION_COMMENT,
            91 => {
                if self.parenthesis_nesting > 0 {
                    self.SwitchTo(IN_PAREN);
                } else if self.in_invocation {
                    self.SwitchTo(NAMED_PARAMETER_EXPRESSION);
                } else {
                    self.SwitchTo(FM_EXPRESSION);
                }
            }
            _ => {}
        }
    }

    fn token_action(&mut self, tok: &mut Token) -> Result<(), TokenMgrError> {
        use NamingConvention::*;
        match tok.kind {
            ATTEMPT | RECOVER | COMPRESS | END_IF | END_LIST | END_ITEMS | END_SEP | END_RECOVER | END_ATTEMPT
            | END_LOCAL | END_GLOBAL | END_ASSIGN | END_FUNCTION | END_MACRO | END_COMPRESS | END_TRANSFORM
            | END_SWITCH | ELSE | BREAK | CONTINUE | SIMPLE_RETURN | HALT | FLUSH | TRIM | LTRIM | RTRIM | NOTRIM
            | DEFAUL | SIMPLE_NESTED | SIMPLE_RECURSE | FALLBACK | END_ESCAPE => {
                self.handle_tag_syntax_and_switch(tok, AutoDetect, DEFAULT)?
            }
            IF | LIST | ITEMS | SWITCH | CASE | ASSIGN | GLOBALASSIGN | LOCALASSIGN | _INCLUDE | IMPORT | FUNCTION
            | MACRO | TRANSFORM | VISIT | STOP | RETURN | CALL | SETTING | NESTED | RECURSE | ESCAPE => {
                self.handle_tag_syntax_and_switch(tok, AutoDetect, FM_EXPRESSION)?
            }
            ELSE_IF => {
                let nc = tag_naming_convention(tok, 4);
                self.handle_tag_syntax_and_switch(tok, nc, FM_EXPRESSION)?
            }
            FOREACH => {
                let nc = tag_naming_convention(tok, 3);
                self.handle_tag_syntax_and_switch(tok, nc, FM_EXPRESSION)?
            }
            END_FOREACH => {
                let nc = tag_naming_convention(tok, 3);
                self.handle_tag_syntax_and_switch(tok, nc, DEFAULT)?
            }
            OUTPUTFORMAT => {
                let nc = tag_naming_convention(tok, 6);
                self.handle_tag_syntax_and_switch(tok, nc, FM_EXPRESSION)?
            }
            END_OUTPUTFORMAT => {
                let nc = tag_naming_convention(tok, 6);
                self.handle_tag_syntax_and_switch(tok, nc, DEFAULT)?
            }
            AUTOESC | END_AUTOESC => {
                let nc = tag_naming_convention(tok, 4);
                self.handle_tag_syntax_and_switch(tok, nc, DEFAULT)?
            }
            NOAUTOESC | END_NOAUTOESC | NOESCAPE | END_NOESCAPE => {
                let nc = tag_naming_convention(tok, 2);
                self.handle_tag_syntax_and_switch(tok, nc, DEFAULT)?
            }
            COMMENT => {
                self.handle_tag_syntax_and_switch(tok, AutoDetect, NO_PARSE)?;
                self.noparse_tag = "comment".into();
            }
            TERSE_COMMENT => {
                self.noparse_tag = "-->".into();
                self.handle_tag_syntax_and_switch(tok, AutoDetect, NO_PARSE)?;
            }
            NOPARSE => {
                let nc = tag_naming_convention(tok, 2);
                self.handle_tag_syntax_and_switch(tok, nc, NO_PARSE)?;
                self.noparse_tag = if nc == CamelCase { "noParse" } else { "noparse" }.into();
            }
            UNIFIED_CALL => self.unified_call(tok),
            UNIFIED_CALL_END => self.unified_call_end(tok),
            FTL_HEADER | TRIVIAL_FTL_HEADER => self.ftl_header(tok),
            UNKNOWN_DIRECTIVE => self.unknown_directive(tok)?,
            DOLLAR_INTERPOLATION_OPENING | HASH_INTERPOLATION_OPENING | SQUARE_BRACKET_INTERPOLATION_OPENING => {
                self.start_interpolation(tok)?
            }
            OPEN_BRACKET => self.bracket_nesting += 1,
            CLOSE_BRACKET => {
                if self.bracket_nesting > 0 {
                    self.bracket_nesting -= 1;
                } else if self.interpolation_syntax == InterpolationSyntax::SquareBracket
                    && self.post_interpolation_lex_state.is_some()
                {
                    self.end_interpolation();
                } else {
                    if !self.squ_brac_tag_syntax
                        && (self.incompatible_improvements >= V_2_3_28
                            || self.interpolation_syntax == InterpolationSyntax::SquareBracket)
                        || self.post_interpolation_lex_state.is_some()
                    {
                        return Err(self.unexpected_closing_token(tok));
                    }
                    tok.kind = DIRECTIVE_END;
                    if self.in_ftl_header {
                        self.eat_newline();
                        self.in_ftl_header = false;
                    }
                    self.SwitchTo(DEFAULT);
                }
            }
            OPEN_PAREN => {
                self.parenthesis_nesting += 1;
                if self.parenthesis_nesting == 1 {
                    self.SwitchTo(IN_PAREN);
                }
            }
            CLOSE_PAREN => {
                self.parenthesis_nesting -= 1;
                if self.parenthesis_nesting == 0 {
                    if self.in_invocation {
                        self.SwitchTo(NAMED_PARAMETER_EXPRESSION);
                    } else {
                        self.SwitchTo(FM_EXPRESSION);
                    }
                }
            }
            OPENING_CURLY_BRACKET => self.curly_bracket_nesting += 1,
            CLOSING_CURLY_BRACKET => {
                if self.curly_bracket_nesting > 0 {
                    self.curly_bracket_nesting -= 1;
                } else if self.interpolation_syntax != InterpolationSyntax::SquareBracket
                    && self.post_interpolation_lex_state.is_some()
                {
                    self.end_interpolation();
                } else {
                    return Err(self.unexpected_closing_token(tok));
                }
            }
            ID => {
                if tok.image.contains('\\') {
                    tok.image = tok.image.chars().filter(|&c| c != '\\').collect();
                }
            }
            OPEN_MISPLACED_INTERPOLATION => {
                let closer = if !tok.image.starts_with('[') { '}' } else { ']' };
                let im = &tok.image;
                return Err(self.error_at(
                    format!(
                        "You can't use {im}...{closer} (an interpolation) here as you are already in \
                         FreeMarker-expression-mode. Thus, instead of {im}myExpression{closer}, just write \
                         myExpression. ({im}...{closer} is only used where otherwise static text is expected, i.e., \
                         outside FreeMarker tags and interpolations, or inside string literals.)"
                    ),
                    tok,
                ));
            }
            DIRECTIVE_END => {
                if self.in_ftl_header {
                    self.eat_newline();
                    self.in_ftl_header = false;
                }
                if self.squ_brac_tag_syntax || self.post_interpolation_lex_state.is_some() {
                    tok.kind = NATURAL_GT;
                } else {
                    self.SwitchTo(DEFAULT);
                }
            }
            EMPTY_DIRECTIVE_END => {
                if self.tag_syntax_established
                    && (self.incompatible_improvements >= V_2_3_28
                        || self.interpolation_syntax == InterpolationSyntax::SquareBracket)
                {
                    let last = tok.image.chars().last().unwrap();
                    if !self.squ_brac_tag_syntax && last != '>' || self.squ_brac_tag_syntax && last != ']' {
                        return Err(self.error_at(format!("The tag shouldn't end with \"{last}\"."), tok));
                    }
                }
                if self.in_ftl_header {
                    self.eat_newline();
                    self.in_ftl_header = false;
                }
                self.SwitchTo(DEFAULT);
            }
            TERSE_COMMENT_END => {
                if self.noparse_tag == "-->" {
                    let square = tok.image.ends_with(']');
                    if (self.squ_brac_tag_syntax && square) || (!self.squ_brac_tag_syntax && !square) {
                        tok.image.push(';');
                        self.SwitchTo(DEFAULT);
                    }
                }
            }
            MAYBE_END => {
                // StringTokenizer(image, " \t\n\r<>[]/#").nextToken()
                let name: String = tok
                    .image
                    .split(|c: char| " \t\n\r<>[]/#".contains(c))
                    .find(|s| !s.is_empty())
                    .unwrap_or("")
                    .to_string();
                if name == self.noparse_tag {
                    tok.image.push(';');
                    self.SwitchTo(DEFAULT);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_tag_syntax_and_switch(
        &mut self,
        tok: &mut Token,
        token_naming_convention: NamingConvention,
        new_lex_state: usize,
    ) -> Result<(), TokenMgrError> {
        let image = tok.image.clone();
        if !self.strict_syntax_mode && token_naming_convention == NamingConvention::CamelCase && !is_strict_tag(&image)
        {
            tok.kind = STATIC_TEXT_NON_WS;
            return Ok(());
        }
        let first = image.chars().next().unwrap();
        if self.autodetect_tag_syntax && !self.tag_syntax_established {
            self.squ_brac_tag_syntax = first == '[';
        }
        if (first == '[' && !self.squ_brac_tag_syntax) || (first == '<' && self.squ_brac_tag_syntax) {
            tok.kind = STATIC_TEXT_NON_WS;
            return Ok(());
        }
        if !self.strict_syntax_mode {
            self.check_naming_convention_with(tok, token_naming_convention)?;
            self.SwitchTo(new_lex_state);
            return Ok(());
        }
        if !self.squ_brac_tag_syntax && !is_strict_tag(&image) {
            tok.kind = STATIC_TEXT_NON_WS;
            return Ok(());
        }
        self.tag_syntax_established = true;
        if self.incompatible_improvements >= V_2_3_28 || self.interpolation_syntax == InterpolationSyntax::SquareBracket
        {
            let last = image.chars().last().unwrap();
            if (last == ']' || last == '>')
                && (!self.squ_brac_tag_syntax && last != '>' || self.squ_brac_tag_syntax && last != ']')
            {
                return Err(self.error_at(format!("The tag shouldn't end with \"{last}\"."), tok));
            }
        }
        self.check_naming_convention_with(tok, token_naming_convention)?;
        self.SwitchTo(new_lex_state);
        Ok(())
    }

    /// `checkNamingConvention(Token)`.
    pub fn check_naming_convention(&mut self, tok: &Token) -> Result<(), TokenMgrError> {
        self.check_naming_convention_with(tok, identifier_naming_convention(&tok.image))
    }

    fn check_naming_convention_with(&mut self, tok: &Token, nc: NamingConvention) -> Result<(), TokenMgrError> {
        if nc != NamingConvention::AutoDetect {
            if self.naming_convention == NamingConvention::AutoDetect {
                self.naming_convention = nc;
                self.naming_convention_estabilisher = Some((tok.image.clone(), tok.begin_line, tok.begin_column));
            } else if self.naming_convention != nc {
                return Err(self.name_convention_mismatch(tok));
            }
        }
        Ok(())
    }

    fn name_convention_mismatch(&self, tok: &Token) -> TokenMgrError {
        let mut m = String::from(
            "Naming convention mismatch. Identifiers that are part of the template language (not the user specified \
             ones) ",
        );
        m.push_str(if self.initial_naming_convention == NamingConvention::AutoDetect {
            "must consistently use the same naming convention within the same template. This template uses "
        } else {
            "must use the configured naming convention, which is the "
        });
        m.push_str(match self.naming_convention {
            NamingConvention::CamelCase => "camel case naming convention (like: exampleName) ",
            NamingConvention::Legacy => {
                "legacy naming convention (directive (tag) names are like examplename, everything else is like \
                 example_name) "
            }
            NamingConvention::AutoDetect => "??? (internal error)",
        });
        if let Some((image, line, column)) = &self.naming_convention_estabilisher {
            m.push_str(&format!(
                "estabilished by auto-detection at line {}, column {column} by token {}",
                crate::error::display_line(*line),
                jquote(java_trim(image))
            ));
        }
        m.push_str(&format!(
            ", but the problematic token, {}, uses a different convention.",
            jquote(java_trim(&tok.image))
        ));
        self.error_at(m, tok)
    }

    fn unified_call(&mut self, tok: &mut Token) {
        let first = tok.image.chars().next().unwrap();
        if self.autodetect_tag_syntax && !self.tag_syntax_established {
            self.squ_brac_tag_syntax = first == '[';
        }
        if self.squ_brac_tag_syntax && first == '<' || !self.squ_brac_tag_syntax && first == '[' {
            tok.kind = STATIC_TEXT_NON_WS;
            return;
        }
        self.tag_syntax_established = true;
        self.SwitchTo(NO_SPACE_EXPRESSION);
    }

    fn unified_call_end(&mut self, tok: &mut Token) {
        let first = tok.image.chars().next().unwrap();
        if self.squ_brac_tag_syntax && first == '<' || !self.squ_brac_tag_syntax && first == '[' {
            tok.kind = STATIC_TEXT_NON_WS;
        }
    }

    fn start_interpolation(&mut self, tok: &mut Token) -> Result<(), TokenMgrError> {
        use InterpolationSyntax::*;
        if self.interpolation_syntax == Legacy && tok.kind == SQUARE_BRACKET_INTERPOLATION_OPENING
            || self.interpolation_syntax == Dollar && tok.kind != DOLLAR_INTERPOLATION_OPENING
            || self.interpolation_syntax == SquareBracket && tok.kind != SQUARE_BRACKET_INTERPOLATION_OPENING
        {
            tok.kind = STATIC_TEXT_NON_WS;
            return Ok(());
        }
        if self.post_interpolation_lex_state.is_some() {
            let closer = if self.interpolation_syntax == SquareBracket { "]" } else { "}" };
            return Err(self.error_at(
                format!(
                    "You can't start an interpolation ({}...{closer}) here as you are inside another interpolation.)",
                    tok.image
                ),
                tok,
            ));
        }
        self.post_interpolation_lex_state = Some(self.cur_lex_state);
        self.SwitchTo(FM_EXPRESSION);
        Ok(())
    }

    fn end_interpolation(&mut self) {
        // SwitchTo(-1) would throw; postInterpolationLexState is set whenever this is reached.
        self.SwitchTo(self.post_interpolation_lex_state.unwrap());
        self.post_interpolation_lex_state = None;
    }

    fn unexpected_closing_token(&self, tok: &Token) -> TokenMgrError {
        self.error_at(
            format!("You can't have an \"{}\" here, as there's nothing open that it could close.", tok.image),
            tok,
        )
    }

    fn eat_newline(&mut self) {
        let mut chars_read = 0;
        loop {
            let Some(c) = self.input.read_char() else {
                self.input.backup(chars_read);
                return;
            };
            chars_read += 1;
            if !java_is_whitespace(c) {
                self.input.backup(chars_read);
                return;
            } else if c == b'\r' as u16 {
                match self.input.read_char() {
                    Some(next) => {
                        if next != b'\n' as u16 {
                            self.input.backup(1);
                        }
                    }
                    None => {
                        // readChar's IOException is caught by the outer handler: back up everything read.
                        self.input.backup(chars_read);
                    }
                }
                return;
            } else if c == b'\n' as u16 {
                return;
            }
        }
    }

    fn ftl_header(&mut self, tok: &mut Token) {
        if !self.tag_syntax_established {
            self.squ_brac_tag_syntax = tok.image.starts_with('[');
            self.tag_syntax_established = true;
            self.autodetect_tag_syntax = false;
        }
        let first = tok.image.chars().next().unwrap();
        let last = tok.image.chars().last().unwrap();
        if (first == '[' && !self.squ_brac_tag_syntax) || (first == '<' && self.squ_brac_tag_syntax) {
            tok.kind = STATIC_TEXT_NON_WS;
        }
        if tok.kind != STATIC_TEXT_NON_WS {
            if last != '>' && last != ']' {
                self.SwitchTo(FM_EXPRESSION);
                self.in_ftl_header = true;
            } else {
                self.eat_newline();
            }
        }
    }

    fn unknown_directive(&mut self, tok: &mut Token) -> Result<(), TokenMgrError> {
        if !self.tag_syntax_established && self.incompatible_improvements < V_2_3_19 {
            tok.kind = STATIC_TEXT_NON_WS;
            return Ok(());
        }
        let first = tok.image.chars().next().unwrap();
        if !self.tag_syntax_established && self.autodetect_tag_syntax {
            self.squ_brac_tag_syntax = first == '[';
            self.tag_syntax_established = true;
        }
        if first == '<' && self.squ_brac_tag_syntax || first == '[' && !self.squ_brac_tag_syntax {
            tok.kind = STATIC_TEXT_NON_WS;
            return Ok(());
        }
        if !self.strict_syntax_mode {
            return Ok(());
        }
        let dn = &tok.image[tok.image.find('#').unwrap() + 1..];
        let err = |detail: String| TokenMgrError {
            detail,
            line: tok.begin_line,
            column: tok.begin_column + 1,
            end_line: tok.end_line,
            end_column: tok.end_column,
        };
        if ALL_BUILT_IN_DIRECTIVE_NAMES.contains(&dn) {
            return Err(err(format!(
                "#{dn} is an existing directive, but the tag is malformed.  (See FreeMarker Manual / Directive \
                 Reference.)"
            )));
        }
        let tip = match dn {
            "set" | "var" => format!(
                "Use #assign or #local or #global, depending on the intented scope (#assign is template-scope). \
                 {PLANNED_DIRECTIVE_HINT}"
            ),
            "else_if" | "elif" => "Use #elseif.".into(),
            "no_escape" => "Use #noescape instead.".into(),
            "method" => "Use #function instead.".into(),
            "head" | "template" | "fm" => "You may meant #ftl.".into(),
            "try" | "atempt" => "You may meant #attempt.".into(),
            "for" | "each" | "iterate" | "iterator" => {
                "You may meant #list (http://freemarker.org/docs/ref_directive_list.html).".into()
            }
            "prefix" => format!("You may meant #import. {PLANNED_DIRECTIVE_HINT}"),
            "item" | "row" | "rows" => "You may meant #items.".into(),
            "separator" | "separate" | "separ" => "You may meant #sep.".into(),
            _ => format!(
                "Help (latest version): http://freemarker.org/docs/ref_directive_alphaidx.html; you're using \
                 FreeMarker {VERSION}."
            ),
        };
        Err(err(format!("Unknown directive: #{dn}. {tip}")))
    }
}

/// `String.trim()`: strips units <= U+0020 from both ends.
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

fn is_strict_tag(image: &str) -> bool {
    let b = image.as_bytes();
    image.chars().count() > 2 && (b[1] == b'#' || b[2] == b'#')
}

/// `getTagNamingConvention`.
fn tag_naming_convention(tok: &Token, idx_in_name: usize) -> NamingConvention {
    let skip = tok.image.chars().take_while(|c| matches!(c, '<' | '[' | '/' | '#')).count();
    let c = tok.image.chars().nth(skip + idx_in_name).unwrap();
    if c.is_ascii_uppercase() { NamingConvention::CamelCase } else { NamingConvention::Legacy }
}

/// The rules of each lexical state as a Thompson NFA over UTF-16 code units.
mod nfa {
    use super::OnceLock;

    pub enum Re {
        Lit(&'static str),
        /// Ranges of units; `true` for a negated class (`~[...]`).
        Class(Vec<(u16, u16)>, bool),
        Seq(Vec<Re>),
        Alt(Vec<Re>),
        Star(Box<Re>),
        Plus(Box<Re>),
        Opt(Box<Re>),
    }

    enum Inst {
        Class(Vec<(u16, u16)>, bool, usize),
        Split(usize, usize),
        Jump(usize),
        Accept(u16),
    }

    pub struct Nfa {
        insts: Vec<Inst>,
        start: usize,
    }

    impl Nfa {
        fn emit(&mut self, i: Inst) -> usize {
            self.insts.push(i);
            self.insts.len() - 1
        }

        /// Compiles `re` so that it continues at `next`; returns its entry.
        fn compile(&mut self, re: &Re, next: usize) -> usize {
            match re {
                Re::Lit(s) => {
                    let units: Vec<u16> = s.encode_utf16().collect();
                    let mut n = next;
                    for &u in units.iter().rev() {
                        n = self.emit(Inst::Class(vec![(u, u)], false, n));
                    }
                    n
                }
                Re::Class(r, neg) => self.emit(Inst::Class(r.clone(), *neg, next)),
                Re::Seq(v) => {
                    let mut n = next;
                    for r in v.iter().rev() {
                        n = self.compile(r, n);
                    }
                    n
                }
                Re::Alt(v) => {
                    let entries: Vec<usize> = v.iter().map(|r| self.compile(r, next)).collect();
                    let mut n = *entries.last().unwrap();
                    for &e in entries.iter().rev().skip(1) {
                        n = self.emit(Inst::Split(e, n));
                    }
                    n
                }
                Re::Star(r) => {
                    let split = self.emit(Inst::Split(0, next));
                    let body = self.compile(r, split);
                    self.insts[split] = Inst::Split(body, next);
                    split
                }
                Re::Plus(r) => {
                    let split = self.emit(Inst::Split(0, next));
                    let body = self.compile(r, split);
                    self.insts[split] = Inst::Split(body, next);
                    body
                }
                Re::Opt(r) => {
                    let body = self.compile(r, next);
                    self.emit(Inst::Split(body, next))
                }
            }
        }

        fn build(rules: Vec<(u16, Re)>) -> Nfa {
            let mut nfa = Nfa { insts: Vec::new(), start: 0 };
            let mut entries = Vec::new();
            for (kind, re) in &rules {
                let acc = nfa.emit(Inst::Accept(*kind));
                entries.push(nfa.compile(re, acc));
            }
            let mut n = *entries.last().unwrap();
            for &e in entries.iter().rev().skip(1) {
                n = nfa.emit(Inst::Split(e, n));
            }
            let _ = nfa.emit(Inst::Jump(n));
            nfa.start = n;
            nfa
        }
    }

    pub struct Sim {
        cur: Vec<usize>,
        next: Vec<usize>,
        mark: Vec<u32>,
        generation: u32,
    }

    impl Sim {
        pub fn new(nfa: &Nfa) -> Sim {
            let mut s = Sim { cur: Vec::new(), next: Vec::new(), mark: vec![0; nfa.insts.len()], generation: 1 };
            let mut set = Vec::new();
            s.add(nfa, nfa.start, &mut set);
            s.cur = set;
            s
        }

        fn add(&mut self, nfa: &Nfa, i: usize, set: &mut Vec<usize>) {
            if self.mark[i] == self.generation {
                return;
            }
            self.mark[i] = self.generation;
            match &nfa.insts[i] {
                Inst::Split(a, b) => {
                    let (a, b) = (*a, *b);
                    self.add(nfa, a, set);
                    self.add(nfa, b, set);
                }
                Inst::Jump(a) => {
                    let a = *a;
                    self.add(nfa, a, set);
                }
                _ => set.push(i),
            }
        }

        /// Advances over `c`; false when no state is left.
        pub fn step(&mut self, nfa: &Nfa, c: u16) -> bool {
            self.generation += 1;
            let mut next = std::mem::take(&mut self.next);
            next.clear();
            let cur = std::mem::take(&mut self.cur);
            for &i in &cur {
                if let Inst::Class(ranges, neg, to) = &nfa.insts[i] {
                    let inside = ranges.iter().any(|&(a, b)| a <= c && c <= b);
                    if inside != *neg {
                        let to = *to;
                        self.add(nfa, to, &mut next);
                    }
                }
            }
            self.next = cur;
            self.cur = next;
            !self.cur.is_empty()
        }

        /// The lowest kind accepted in the current state set.
        pub fn accepted(&self, nfa: &Nfa) -> Option<u16> {
            self.cur.iter().filter_map(|&i| if let Inst::Accept(k) = nfa.insts[i] { Some(k) } else { None }).min()
        }
    }

    fn lit(s: &'static str) -> Re {
        Re::Lit(s)
    }
    fn alt(v: Vec<Re>) -> Re {
        Re::Alt(v)
    }
    fn seq(v: Vec<Re>) -> Re {
        Re::Seq(v)
    }
    fn star(r: Re) -> Re {
        Re::Star(Box::new(r))
    }
    fn plus(r: Re) -> Re {
        Re::Plus(Box::new(r))
    }
    fn opt(r: Re) -> Re {
        Re::Opt(Box::new(r))
    }
    fn chars(s: &str) -> Vec<(u16, u16)> {
        s.encode_utf16().map(|u| (u, u)).collect()
    }
    fn any_of(s: &str) -> Re {
        Re::Class(chars(s), false)
    }
    fn none_of(s: &str) -> Re {
        Re::Class(chars(s), true)
    }
    fn range(a: char, b: char) -> (u16, u16) {
        (a as u16, b as u16)
    }

    fn blank() -> Re {
        any_of(" \t\n\r")
    }
    fn start_tag() -> Re {
        alt(vec![lit("<"), lit("<#"), lit("[#")])
    }
    fn end_tag() -> Re {
        alt(vec![lit("</"), lit("</#"), lit("[/#")])
    }
    fn close_tag1() -> Re {
        seq(vec![star(blank()), alt(vec![lit(">"), lit("]")])])
    }
    fn close_tag2() -> Re {
        seq(vec![star(blank()), opt(lit("/")), alt(vec![lit(">"), lit("]")])])
    }
    fn st(name: Re, end: Re) -> Re {
        seq(vec![start_tag(), name, end])
    }
    fn et(name: Re) -> Re {
        seq(vec![end_tag(), name, close_tag1()])
    }
    fn either(a: &'static str, b: &'static str) -> Re {
        alt(vec![lit(a), lit(b)])
    }
    fn ascii_digit() -> Re {
        Re::Class(vec![range('0', '9')], false)
    }

    #[rustfmt::skip]
    const ID_START_RANGES: [(u16, u16); 130] = [
    (0x0024, 0x0024), (0x0040, 0x005a), (0x005f, 0x005f), (0x0061, 0x007a), (0x00aa, 0x00aa), (0x00b5, 0x00b5),
    (0x00ba, 0x00ba), (0x00c0, 0x00d6), (0x00d8, 0x00f6), (0x00f8, 0x1fff), (0x2071, 0x2071), (0x207f, 0x207f),
    (0x2090, 0x209c), (0x2102, 0x2102), (0x2107, 0x2107), (0x210a, 0x2113), (0x2115, 0x2115), (0x2119, 0x211d),
    (0x2124, 0x2124), (0x2126, 0x2126), (0x2128, 0x2128), (0x212a, 0x212d), (0x212f, 0x2139), (0x213c, 0x213f),
    (0x2145, 0x2149), (0x214e, 0x214e), (0x2183, 0x2184), (0x2c00, 0x2c2e), (0x2c30, 0x2c5e), (0x2c60, 0x2ce4),
    (0x2ceb, 0x2cee), (0x2cf2, 0x2cf3), (0x2d00, 0x2d25), (0x2d27, 0x2d27), (0x2d2d, 0x2d2d), (0x2d30, 0x2d67),
    (0x2d6f, 0x2d6f), (0x2d80, 0x2d96), (0x2da0, 0x2da6), (0x2da8, 0x2dae), (0x2db0, 0x2db6), (0x2db8, 0x2dbe),
    (0x2dc0, 0x2dc6), (0x2dc8, 0x2dce), (0x2dd0, 0x2dd6), (0x2dd8, 0x2dde), (0x2e2f, 0x2e2f), (0x3005, 0x3006),
    (0x3031, 0x3035), (0x303b, 0x303c), (0x3040, 0x318f), (0x31a0, 0x31ba), (0x31f0, 0x31ff), (0x3300, 0x337f),
    (0x3400, 0x4db5), (0x4e00, 0xa48c), (0xa4d0, 0xa4fd), (0xa500, 0xa60c), (0xa610, 0xa62b), (0xa640, 0xa66e),
    (0xa67f, 0xa697), (0xa6a0, 0xa6e5), (0xa717, 0xa71f), (0xa722, 0xa788), (0xa78b, 0xa78e), (0xa790, 0xa793),
    (0xa7a0, 0xa7aa), (0xa7f8, 0xa801), (0xa803, 0xa805), (0xa807, 0xa80a), (0xa80c, 0xa822), (0xa840, 0xa873),
    (0xa882, 0xa8b3), (0xa8d0, 0xa8d9), (0xa8f2, 0xa8f7), (0xa8fb, 0xa8fb), (0xa900, 0xa925), (0xa930, 0xa946),
    (0xa960, 0xa97c), (0xa984, 0xa9b2), (0xa9cf, 0xa9d9), (0xaa00, 0xaa28), (0xaa40, 0xaa42), (0xaa44, 0xaa4b),
    (0xaa50, 0xaa59), (0xaa60, 0xaa76), (0xaa7a, 0xaa7a), (0xaa80, 0xaaaf), (0xaab1, 0xaab1), (0xaab5, 0xaab6),
    (0xaab9, 0xaabd), (0xaac0, 0xaac0), (0xaac2, 0xaac2), (0xaadb, 0xaadd), (0xaae0, 0xaaea), (0xaaf2, 0xaaf4),
    (0xab01, 0xab06), (0xab09, 0xab0e), (0xab11, 0xab16), (0xab20, 0xab26), (0xab28, 0xab2e), (0xabc0, 0xabe2),
    (0xabf0, 0xabf9), (0xac00, 0xd7a3), (0xd7b0, 0xd7c6), (0xd7cb, 0xd7fb), (0xf900, 0xfb06), (0xfb13, 0xfb17),
    (0xfb1d, 0xfb1d), (0xfb1f, 0xfb28), (0xfb2a, 0xfb36), (0xfb38, 0xfb3c), (0xfb3e, 0xfb3e), (0xfb40, 0xfb41),
    (0xfb43, 0xfb44), (0xfb46, 0xfbb1), (0xfbd3, 0xfd3d), (0xfd50, 0xfd8f), (0xfd92, 0xfdc7), (0xfdf0, 0xfdfb),
    (0xfe70, 0xfe74), (0xfe76, 0xfefc), (0xff10, 0xff19), (0xff21, 0xff3a), (0xff41, 0xff5a), (0xff66, 0xffbe),
    (0xffc2, 0xffc7), (0xffca, 0xffcf), (0xffd2, 0xffd7), (0xffda, 0xffdc),
    ];

    fn id_start_char() -> Re {
        alt(vec![Re::Class(ID_START_RANGES.to_vec(), false), seq(vec![lit("\\"), any_of("-.:#")])])
    }

    fn id() -> Re {
        seq(vec![id_start_char(), star(alt(vec![id_start_char(), ascii_digit()]))])
    }

    /// The rules of the first `TOKEN` block (DEFAULT only), kinds 6..=78.
    fn directive_rules() -> Vec<(u16, Re)> {
        use crate::jj::*;
        let b = blank;
        vec![
            (ATTEMPT, st(lit("attempt"), close_tag1())),
            (RECOVER, st(lit("recover"), close_tag1())),
            (IF, st(lit("if"), b())),
            (ELSE_IF, st(seq(vec![lit("else"), any_of("iI"), lit("f")]), b())),
            (LIST, st(lit("list"), b())),
            (ITEMS, seq(vec![start_tag(), lit("items"), plus(b()), lit("as"), b()])),
            (SEP, st(lit("sep"), close_tag1())),
            (FOREACH, st(seq(vec![lit("for"), any_of("eE"), lit("ach")]), b())),
            (SWITCH, st(lit("switch"), b())),
            (CASE, st(lit("case"), b())),
            (ASSIGN, st(lit("assign"), b())),
            (GLOBALASSIGN, st(lit("global"), b())),
            (LOCALASSIGN, st(lit("local"), b())),
            (_INCLUDE, st(lit("include"), b())),
            (IMPORT, st(lit("import"), b())),
            (FUNCTION, st(lit("function"), b())),
            (MACRO, st(lit("macro"), b())),
            (TRANSFORM, st(lit("transform"), b())),
            (VISIT, st(lit("visit"), b())),
            (STOP, st(lit("stop"), b())),
            (RETURN, st(lit("return"), b())),
            (CALL, st(lit("call"), b())),
            (SETTING, st(lit("setting"), b())),
            (OUTPUTFORMAT, st(seq(vec![lit("output"), any_of("fF"), lit("ormat")]), b())),
            (AUTOESC, st(seq(vec![lit("auto"), any_of("eE"), lit("sc")]), close_tag1())),
            (NOAUTOESC, st(seq(vec![lit("no"), either("autoe", "AutoE"), lit("sc")]), close_tag1())),
            (COMPRESS, st(lit("compress"), close_tag1())),
            (COMMENT, st(lit("comment"), close_tag1())),
            (TERSE_COMMENT, seq(vec![any_of("<["), lit("#--")])),
            (NOPARSE, st(seq(vec![lit("no"), any_of("pP"), lit("arse")]), close_tag1())),
            (END_IF, et(lit("if"))),
            (END_LIST, et(lit("list"))),
            (END_ITEMS, et(lit("items"))),
            (END_SEP, et(lit("sep"))),
            (END_RECOVER, et(lit("recover"))),
            (END_ATTEMPT, et(lit("attempt"))),
            (END_FOREACH, et(seq(vec![lit("for"), any_of("eE"), lit("ach")]))),
            (END_LOCAL, et(lit("local"))),
            (END_GLOBAL, et(lit("global"))),
            (END_ASSIGN, et(lit("assign"))),
            (END_FUNCTION, et(lit("function"))),
            (END_MACRO, et(lit("macro"))),
            (END_OUTPUTFORMAT, et(seq(vec![lit("output"), any_of("fF"), lit("ormat")]))),
            (END_AUTOESC, et(seq(vec![lit("auto"), any_of("eE"), lit("sc")]))),
            (END_NOAUTOESC, et(seq(vec![lit("no"), either("autoe", "AutoE"), lit("sc")]))),
            (END_COMPRESS, et(lit("compress"))),
            (END_TRANSFORM, et(lit("transform"))),
            (END_SWITCH, et(lit("switch"))),
            (ELSE, st(lit("else"), close_tag2())),
            (BREAK, st(lit("break"), close_tag2())),
            (CONTINUE, st(lit("continue"), close_tag2())),
            (SIMPLE_RETURN, st(lit("return"), close_tag2())),
            (HALT, st(lit("stop"), close_tag2())),
            (FLUSH, st(lit("flush"), close_tag2())),
            (TRIM, st(lit("t"), close_tag2())),
            (LTRIM, st(lit("lt"), close_tag2())),
            (RTRIM, st(lit("rt"), close_tag2())),
            (NOTRIM, st(lit("nt"), close_tag2())),
            (DEFAUL, st(lit("default"), close_tag1())),
            (SIMPLE_NESTED, st(lit("nested"), close_tag2())),
            (NESTED, st(lit("nested"), b())),
            (SIMPLE_RECURSE, st(lit("recurse"), close_tag2())),
            (RECURSE, st(lit("recurse"), b())),
            (FALLBACK, st(lit("fallback"), close_tag2())),
            (ESCAPE, st(lit("escape"), b())),
            (END_ESCAPE, et(lit("escape"))),
            (NOESCAPE, st(seq(vec![lit("no"), any_of("eE"), lit("scape")]), close_tag1())),
            (END_NOESCAPE, et(seq(vec![lit("no"), any_of("eE"), lit("scape")]))),
            (UNIFIED_CALL, either("<@", "[@")),
            (
                UNIFIED_CALL_END,
                seq(vec![any_of("<["), lit("/@"), opt(seq(vec![id(), star(seq(vec![lit("."), id()]))])), close_tag1()]),
            ),
            (FTL_HEADER, seq(vec![either("<#ftl", "[#ftl"), b()])),
            (TRIVIAL_FTL_HEADER, seq(vec![either("<#ftl", "[#ftl"), opt(lit("/")), any_of(">]")])),
            (
                UNKNOWN_DIRECTIVE,
                seq(vec![
                    alt(vec![lit("[#"), lit("[/#"), lit("<#"), lit("</#")]),
                    plus(Re::Class(vec![range('a', 'z'), range('A', 'Z'), range('_', '_')], false)),
                ]),
            ),
        ]
    }

    fn static_text_rules() -> Vec<(u16, Re)> {
        use crate::jj::*;
        vec![
            (STATIC_TEXT_WS, plus(any_of("\n\r\t "))),
            (STATIC_TEXT_NON_WS, plus(none_of("$<#[{\n\r\t "))),
            (STATIC_TEXT_FALSE_ALARM, any_of("$#<[{")),
            (DOLLAR_INTERPOLATION_OPENING, lit("${")),
            (HASH_INTERPOLATION_OPENING, lit("#{")),
            (SQUARE_BRACKET_INTERPOLATION_OPENING, lit("[=")),
        ]
    }

    /// Skips 85 and 86 of FM_EXPRESSION, IN_PAREN and NAMED_PARAMETER_EXPRESSION.
    fn expression_skips() -> Vec<(u16, Re)> {
        vec![(85, plus(blank())), (86, seq(vec![any_of("<["), any_of("#!"), lit("--")]))]
    }

    /// The tokens shared by the expression states, kinds 93..=143.
    fn expression_rules() -> Vec<(u16, Re)> {
        use crate::jj::*;
        let escaped_char = || {
            seq(vec![
                lit("\\"),
                alt(vec![
                    any_of("ntrfbgla\\'\"{="),
                    seq(vec![lit("x"), Re::Class(vec![range('0', '9'), range('A', 'F'), range('a', 'f')], false)]),
                ]),
            ])
        };
        vec![
            (
                STRING_LITERAL,
                alt(vec![
                    seq(vec![lit("\""), star(alt(vec![none_of("\"\\"), escaped_char()])), lit("\"")]),
                    seq(vec![lit("'"), star(alt(vec![none_of("'\\"), escaped_char()])), lit("'")]),
                ]),
            ),
            (
                RAW_STRING,
                seq(vec![
                    lit("r"),
                    alt(vec![
                        seq(vec![lit("\""), star(none_of("\"")), lit("\"")]),
                        seq(vec![lit("'"), star(none_of("'")), lit("'")]),
                    ]),
                ]),
            ),
            (FALSE, lit("false")),
            (TRUE, lit("true")),
            (INTEGER, plus(ascii_digit())),
            (DECIMAL, seq(vec![plus(ascii_digit()), lit("."), plus(ascii_digit())])),
            (DOT, lit(".")),
            (DOT_DOT, lit("..")),
            (DOT_DOT_LESS, either("..<", "..!")),
            (DOT_DOT_ASTERISK, lit("..*")),
            (BUILT_IN, lit("?")),
            (EXISTS, lit("??")),
            (EQUALS, lit("=")),
            (DOUBLE_EQUALS, lit("==")),
            (NOT_EQUALS, lit("!=")),
            (PLUS_EQUALS, lit("+=")),
            (MINUS_EQUALS, lit("-=")),
            (TIMES_EQUALS, lit("*=")),
            (DIV_EQUALS, lit("/=")),
            (MOD_EQUALS, lit("%=")),
            (PLUS_PLUS, lit("++")),
            (MINUS_MINUS, lit("--")),
            (LESS_THAN, alt(vec![lit("lt"), lit("\\lt"), lit("<"), lit("&lt;")])),
            (LESS_THAN_EQUALS, alt(vec![lit("lte"), lit("\\lte"), lit("<="), lit("&lt;=")])),
            (ESCAPED_GT, alt(vec![lit("gt"), lit("\\gt"), lit("&gt;")])),
            (ESCAPED_GTE, alt(vec![lit("gte"), lit("\\gte"), lit("&gt;=")])),
            (LAMBDA_ARROW, either("->", "-&gt;")),
            (PLUS, lit("+")),
            (MINUS, lit("-")),
            (TIMES, lit("*")),
            (DOUBLE_STAR, lit("**")),
            (ELLIPSIS, lit("...")),
            (DIVIDE, lit("/")),
            (PERCENT, lit("%")),
            (AND, alt(vec![lit("&"), lit("&&"), lit("&amp;&amp;"), lit("\\and")])),
            (OR, either("|", "||")),
            (EXCLAM, lit("!")),
            (COMMA, lit(",")),
            (SEMICOLON, lit(";")),
            (COLON, lit(":")),
            (OPEN_BRACKET, lit("[")),
            (CLOSE_BRACKET, lit("]")),
            (OPEN_PAREN, lit("(")),
            (CLOSE_PAREN, lit(")")),
            (OPENING_CURLY_BRACKET, lit("{")),
            (CLOSING_CURLY_BRACKET, lit("}")),
            (IN, lit("in")),
            (AS, lit("as")),
            (USING, lit("using")),
            (ID, id()),
            (OPEN_MISPLACED_INTERPOLATION, alt(vec![lit("${"), lit("#{"), lit("[=")])),
        ]
    }

    fn directive_end_rules() -> Vec<(u16, Re)> {
        use crate::jj::*;
        vec![(DIRECTIVE_END, lit(">")), (EMPTY_DIRECTIVE_END, either("/>", "/]"))]
    }

    fn build_states() -> Vec<Nfa> {
        use crate::jj::*;
        let mut states = Vec::new();
        // DEFAULT
        let mut r = directive_rules();
        r.extend(static_text_rules());
        states.push(r);
        // NO_DIRECTIVE
        states.push(static_text_rules());
        // FM_EXPRESSION
        let mut r = expression_skips();
        r.extend(expression_rules());
        r.extend(directive_end_rules());
        states.push(r);
        // IN_PAREN
        let mut r = expression_skips();
        r.extend(expression_rules());
        r.push((NATURAL_GT, lit(">")));
        r.push((NATURAL_GTE, lit(">=")));
        states.push(r);
        // NAMED_PARAMETER_EXPRESSION
        let mut r = expression_skips();
        r.extend(expression_rules());
        r.extend(directive_end_rules());
        r.push((TERMINATING_EXCLAM, seq(vec![lit("!"), plus(any_of("\n\r\t "))])));
        states.push(r);
        // EXPRESSION_COMMENT
        states.push(vec![
            (87, plus(none_of("->]"))),
            (88, lit(">")),
            (89, lit("]")),
            (90, lit("-")),
            (91, either("-->", "--]")),
        ]);
        // NO_SPACE_EXPRESSION
        let mut r = expression_rules();
        r.extend(directive_end_rules());
        r.push((TERMINATING_WHITESPACE, plus(any_of("\n\r\t "))));
        states.push(r);
        // NO_PARSE
        states.push(vec![
            (TERSE_COMMENT_END, either("-->", "--]")),
            (
                MAYBE_END,
                seq(vec![
                    any_of("<["),
                    lit("/"),
                    opt(lit("#")),
                    plus(Re::Class(vec![range('a', 'z'), range('A', 'Z')], false)),
                    star(any_of(" \t\n\r")),
                    any_of(">]"),
                ]),
            ),
            (KEEP_GOING, plus(none_of("<[-"))),
            (LONE_LESS_THAN_OR_DASH, any_of("<[-")),
        ]);
        states.into_iter().map(Nfa::build).collect()
    }

    pub fn states() -> &'static [Nfa] {
        static STATES: OnceLock<Vec<Nfa>> = OnceLock::new();
        STATES.get_or_init(build_states)
    }
}
