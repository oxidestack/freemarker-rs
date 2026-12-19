//! The tree [`crate::parser`] builds: FreeMarker's `Expression` and `TemplateElement` subclasses, one variant each,
//! with the fields their constructors receive in `FMParser`, and their source positions (`TemplateObject`'s
//! `beginLine`, `beginColumn`, `endLine`, `endColumn`). Elements keep their children in one list, as
//! `TemplateElement.childBuffer` does, so the post-parse cleanup and the engine walk them as FreeMarker does.

use crate::builtins::Category;
use crate::lexer::jquote;

/// A source range: first and last character, 1-based, columns counted with tab size 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Loc {
    pub begin_line: i32,
    pub begin_column: i32,
    pub end_line: i32,
    pub end_column: i32,
}

/// The output formats `Configuration.getOutputFormat` knows by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputFormat {
    Undefined,
    Html,
    Xhtml,
    Xml,
    Rtf,
    PlainText,
    Css,
    JavaScript,
    Json,
    /// `CombinedMarkupOutputFormat`; `name` is `None` where FreeMarker's constructor leaves it null.
    Combined {
        name: Option<String>,
        outer: Box<OutputFormat>,
        inner: Box<OutputFormat>,
    },
}

impl OutputFormat {
    pub fn standard(name: &str) -> Option<OutputFormat> {
        Some(match name {
            "undefined" => OutputFormat::Undefined,
            "HTML" => OutputFormat::Html,
            "XHTML" => OutputFormat::Xhtml,
            "XML" => OutputFormat::Xml,
            "RTF" => OutputFormat::Rtf,
            "plainText" => OutputFormat::PlainText,
            "CSS" => OutputFormat::Css,
            "JavaScript" => OutputFormat::JavaScript,
            "JSON" => OutputFormat::Json,
            _ => return None,
        })
    }

    /// `new CombinedMarkupOutputFormat(outer, inner)`: named `outer{inner}` (the constructor that takes a name leaves
    /// it null, see [`OutputFormat::Combined`]).
    pub fn combined(outer: OutputFormat, inner: OutputFormat) -> OutputFormat {
        OutputFormat::Combined {
            name: Some(format!("{}{{{}}}", outer.name(), inner.name())),
            outer: Box::new(outer),
            inner: Box::new(inner),
        }
    }

    /// `getName()`; "null" for a combined format without a name.
    pub fn name(&self) -> String {
        match self {
            OutputFormat::Undefined => "undefined".into(),
            OutputFormat::Html => "HTML".into(),
            OutputFormat::Xhtml => "XHTML".into(),
            OutputFormat::Xml => "XML".into(),
            OutputFormat::Rtf => "RTF".into(),
            OutputFormat::PlainText => "plainText".into(),
            OutputFormat::Css => "CSS".into(),
            OutputFormat::JavaScript => "JavaScript".into(),
            OutputFormat::Json => "JSON".into(),
            OutputFormat::Combined { name, .. } => name.clone().unwrap_or_else(|| "null".into()),
        }
    }

    /// `instanceof MarkupOutputFormat`.
    pub fn is_markup(&self) -> bool {
        matches!(
            self,
            OutputFormat::Html
                | OutputFormat::Xhtml
                | OutputFormat::Xml
                | OutputFormat::Rtf
                | OutputFormat::Combined { .. }
        )
    }

    pub fn is_auto_escaped_by_default(&self) -> bool {
        match self {
            OutputFormat::Combined { outer, .. } => outer.is_auto_escaped_by_default(),
            f => f.is_markup(),
        }
    }

    /// `getMimeType()`.
    pub fn mime_type(&self) -> Option<&'static str> {
        match self {
            OutputFormat::Undefined => None,
            OutputFormat::Html => Some("text/html"),
            OutputFormat::Xhtml => Some("application/xhtml+xml"),
            OutputFormat::Xml => Some("application/xml"),
            OutputFormat::Rtf => Some("application/rtf"),
            OutputFormat::PlainText => Some("text/plain"),
            OutputFormat::Css => Some("text/css"),
            OutputFormat::JavaScript => Some("application/javascript"),
            OutputFormat::Json => Some("application/json"),
            OutputFormat::Combined { outer, .. } => outer.mime_type(),
        }
    }

    fn class(&self) -> &'static str {
        match self {
            OutputFormat::Undefined => "UndefinedOutputFormat",
            OutputFormat::Html => "HTMLOutputFormat",
            OutputFormat::Xhtml => "XHTMLOutputFormat",
            OutputFormat::Xml => "XMLOutputFormat",
            OutputFormat::Rtf => "RTFOutputFormat",
            OutputFormat::PlainText => "PlainTextOutputFormat",
            OutputFormat::Css => "CSSOutputFormat",
            OutputFormat::JavaScript => "JavaScriptOutputFormat",
            OutputFormat::Json => "JSONOutputFormat",
            OutputFormat::Combined { .. } => "CombinedMarkupOutputFormat",
        }
    }
}

/// `OutputFormat.toString()`.
impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mime = match self.mime_type() {
            Some(m) => jquote(m),
            None => "null".into(),
        };
        write!(f, "{}(mimeType={}, class=f.c.{})", self.name(), mime, self.class())
    }
}

/// `Configuration.*_AUTO_ESCAPING_POLICY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoEscapingPolicy {
    EnableIfDefault,
    EnableIfSupported,
    Disable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub loc: Loc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticOp {
    Subtraction,
    Multiplication,
    Division,
    Modulo,
}

/// `Range.END_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeEnd {
    Inclusive,
    Exclusive,
    Unbound,
    SizeLimited,
}

/// The value a `BuiltinVariable` gets at parse time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseTimeValue {
    String(String),
    Boolean(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// `NumberLiteral`: the literal's source text (`ArithmeticEngine.toNumber` makes it a `BigDecimal`).
    Number(String),
    /// `StringLiteral`: the decoded value, and the parts when it holds interpolations (`dynamicValue`).
    String {
        value: String,
        dynamic: Option<Vec<StringPart>>,
    },
    Boolean(bool),
    List(Vec<Expr>),
    Hash(Vec<(Expr, Expr)>),
    Identifier(String),
    Parenthetical(Box<Expr>),
    Not(Box<Expr>),
    UnaryPlusMinus {
        exp: Box<Expr>,
        minus: bool,
    },
    AddConcat(Box<Expr>, Box<Expr>),
    Arithmetic {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        op: ArithmeticOp,
    },
    /// `ComparisonExpression`; `op` is the operator token's image.
    Comparison {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        op: String,
    },
    Range {
        lhs: Box<Expr>,
        rhs: Option<Box<Expr>>,
        end: RangeEnd,
    },
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Dot {
        target: Box<Expr>,
        key: String,
    },
    DynamicKey {
        target: Box<Expr>,
        key: Box<Expr>,
    },
    MethodCall {
        target: Box<Expr>,
        args: Vec<Expr>,
    },
    BuiltIn(Box<BuiltIn>),
    DefaultTo {
        lhs: Box<Expr>,
        rhs: Option<Box<Expr>>,
    },
    Exists(Box<Expr>),
    BuiltinVariable {
        name: String,
        parse_time_value: Option<ParseTimeValue>,
    },
    /// `LocalLambdaExpression`: parameter names with their locations; `parenthesized` when written `(x) -> ...`.
    Lambda {
        params: Vec<(String, Loc)>,
        parenthesized: bool,
        body: Box<Expr>,
    },
}

/// A part of a string literal with interpolations: text, or a `${...}` / `#{...}` element.
#[derive(Debug, Clone, PartialEq)]
pub enum StringPart {
    Text(String),
    Interpolation(Box<Element>),
}

/// What a `SpecialBuiltIn` was bound to at parse time.
#[derive(Debug, Clone, PartialEq)]
pub enum BuiltInBinding {
    None,
    /// `BuiltInForLoopVariable.bindToLoopVariable`.
    LoopVariable(String),
    /// `MarkupOutputFormatBoundBuiltIn.bindToMarkupOutputFormat`.
    MarkupOutputFormat(OutputFormat),
    /// `OutputFormatBoundBuiltIn.bindToOutputFormat`.
    OutputFormat(OutputFormat, AutoEscapingPolicy),
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuiltIn {
    /// The name as written (`key`).
    pub key: String,
    pub target: Expr,
    pub category: Category,
    /// The implementing class at `incompatible_improvements` 2.3.0 (see [`crate::builtins`]).
    pub class: &'static str,
    pub binding: BuiltInBinding,
    /// Parse-time parameters (`?then(...)`, `?filter(...)`, ...).
    pub args: Option<Vec<Expr>>,
    /// `BuiltInWithDirectCallOptimization.setDirectlyCalled`.
    pub directly_called: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Namespace,
    Global,
    Local,
}

/// `Assignment.operatorType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Equals,
    PlusEquals,
    Arithmetic(ArithmeticOp),
    PlusPlus,
    MinusMinus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionKind {
    If,
    ElseIf,
    Else,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub kind: ElementKind,
    pub loc: Loc,
    /// `childBuffer`.
    pub children: Vec<Element>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElementKind {
    /// `TextBlock`.
    Text {
        text: String,
        unparsed: bool,
    },
    /// `DollarVariable` (`${...}` / `[=...]`).
    Interpolation {
        exp: Expr,
        escaped: Expr,
        output_format: OutputFormat,
        auto_escape: bool,
        /// The template's `interpolation_syntax` is square bracket, so `dump` writes `[=...]`
        /// (`DollarVariable.dump`).
        square_bracket_syntax: bool,
    },
    /// `NumericalOutput` (`#{...}`), with `(minFracDigits, maxFracDigits)` when a format was given.
    NumericalInterpolation {
        exp: Expr,
        format: Option<(i32, i32)>,
        auto_escape_format: Option<OutputFormat>,
    },
    /// `IfBlock`: children are `Conditional`s.
    If,
    /// `ConditionalBlock`.
    Conditional {
        condition: Option<Expr>,
        kind: ConditionKind,
    },
    /// `AttemptBlock`: children are the attempted section and the `Recover`.
    Attempt,
    Recover,
    /// `IteratorBlock` (`#list`, `#foreach`).
    List {
        exp: Expr,
        loop_var: Option<String>,
        loop_var2: Option<String>,
        hash_listing: bool,
        for_each: bool,
    },
    /// `ListElseContainer`: children are the `List` and the `ElseOfList`.
    ListElseContainer,
    ElseOfList,
    Items {
        loop_var: String,
        loop_var2: Option<String>,
    },
    Sep,
    Visit {
        node: Expr,
        namespaces: Option<Expr>,
    },
    Recurse {
        node: Option<Expr>,
        namespaces: Option<Expr>,
    },
    Fallback,
    Break,
    Continue,
    Return(Option<Expr>),
    Stop(Option<Expr>),
    /// `BodyInstruction`.
    Nested(Option<Vec<Expr>>),
    Flush,
    Trim {
        left: bool,
        right: bool,
    },
    Assignment {
        var_name: String,
        op: AssignOp,
        value: Option<Expr>,
        scope: Scope,
        namespace: Option<Expr>,
    },
    /// `AssignmentInstruction`: children are `Assignment`s.
    AssignmentInstruction {
        scope: Scope,
        namespace: Option<Expr>,
    },
    BlockAssignment {
        var_name: String,
        scope: Scope,
        namespace: Option<Expr>,
        markup_output_format: Option<OutputFormat>,
    },
    Include {
        name: Expr,
        encoding: Option<Expr>,
        parse: Option<Expr>,
        ignore_missing: Option<Expr>,
    },
    /// `LibraryLoad`.
    Import {
        name: Expr,
        namespace: String,
    },
    Macro {
        name: String,
        /// Parameters in declaration order, with their default values.
        params: Vec<(String, Option<Expr>)>,
        catch_all: Option<String>,
        function: bool,
        requires_args: bool,
    },
    /// `CompressedBlock`.
    Compress,
    /// `UnifiedCall`: `<@...>` or the legacy `#call`.
    UnifiedCall {
        name_exp: Expr,
        positional_args: Option<Vec<Expr>>,
        /// Named arguments; a repeated name keeps its first position and its last value (`HashMap.put`).
        named_args: Option<Vec<(String, Expr)>>,
        body_params: Option<Vec<String>>,
        legacy_syntax: bool,
    },
    Comment(String),
    /// `TransformBlock`; children are `None` for an empty-tag transform.
    Transform {
        exp: Expr,
        args: Option<Vec<(String, Expr)>>,
        has_body: bool,
    },
    /// `SwitchBlock`: children are the ignored whitespace and comments before the first case, then the `Case`s.
    Switch {
        exp: Expr,
        first_case_index: usize,
    },
    Case {
        condition: Option<Expr>,
    },
    /// `EscapeBlock`.
    Escape {
        variable: String,
        exp: Expr,
        escaped: Expr,
    },
    NoEscape,
    OutputFormatBlock {
        param: Expr,
    },
    AutoEsc,
    NoAutoEsc,
    /// `PropertySetting`.
    Setting {
        key: String,
        value: Expr,
    },
    MixedContent,
}

impl Element {
    pub fn new(kind: ElementKind, loc: Loc, children: Vec<Element>) -> Element {
        Element { kind, loc, children }
    }
}

/// `_CoreStringUtils.backslashEscapeIdentifier`.
pub fn backslash_escape_identifier(name: &str) -> String {
    let mut s = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '-' | '.' | ':' | '#') {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

/// `StringUtil.FTLStringLiteralEnc(s, quotation)` (without adding the quotation marks); `quotation` is `'"'`,
/// `'\''` or `'\0'` (escape both).
pub fn ftl_string_literal_enc(s: &str, quotation: char) -> String {
    let other = match quotation {
        '"' => '\'',
        '\'' => '"',
        _ => '\0',
    };
    let chars: Vec<char> = s.chars().collect();
    let mut buf = String::with_capacity(s.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        let escape: Option<char> = if c == '=' {
            if i > 0 && chars[i - 1] == '[' { Some('=') } else { None }
        } else if (c as u32) <= b'\\' as u32 {
            match c {
                '\\' => Some('\\'),
                '\'' => Some('\''),
                '"' => Some('"'),
                '<' => Some('l'),
                '>' => Some('g'),
                '&' => Some('a'),
                '\u{8}' => Some('b'),
                '\t' => Some('t'),
                '\n' => Some('n'),
                '\u{c}' => Some('f'),
                '\r' => Some('r'),
                c if (c as u32) < 32 => Some('\u{1}'),
                _ => None,
            }
        } else if c == '{' && i > 0 && (chars[i - 1] == '$' || chars[i - 1] == '#') {
            Some('{')
        } else {
            None
        };
        match escape {
            None => buf.push(c),
            Some(e) if e == other && other != '\0' => buf.push(c),
            Some('\u{1}') => {
                let n = c as u32;
                buf.push_str("\\x00");
                buf.push(std::char::from_digit((n >> 4) & 0xf, 16).unwrap().to_ascii_uppercase());
                buf.push(std::char::from_digit(n & 0xf, 16).unwrap().to_ascii_uppercase());
            }
            Some(e) => {
                buf.push('\\');
                buf.push(e);
            }
        }
    }
    buf
}

/// `StringUtil.ftlQuote`.
pub fn ftl_quote(s: &str) -> String {
    let q = if s.contains('"') && !s.contains('\'') { '\'' } else { '"' };
    format!("{q}{}{q}", ftl_string_literal_enc(s, q))
}

/// `new BigDecimal(s).toString()` for an FTL `INTEGER` or `DECIMAL` literal.
pub fn big_decimal_to_string(s: &str) -> String {
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i, f),
        None => (s, ""),
    };
    let digits: String = format!("{int}{frac}");
    let unscaled = digits.trim_start_matches('0');
    let unscaled = if unscaled.is_empty() { "0" } else { unscaled };
    let scale = frac.len() as i64;
    let adjusted = unscaled.len() as i64 - 1 - scale;
    if adjusted >= -6 {
        if scale == 0 {
            unscaled.to_string()
        } else if (unscaled.len() as i64) > scale {
            let p = unscaled.len() - scale as usize;
            format!("{}.{}", &unscaled[..p], &unscaled[p..])
        } else {
            format!("0.{}{}", "0".repeat((scale as usize) - unscaled.len()), unscaled)
        }
    } else {
        let mantissa =
            if unscaled.len() > 1 { format!("{}.{}", &unscaled[..1], &unscaled[1..]) } else { unscaled.to_string() };
        format!("{mantissa}E{adjusted}")
    }
}

impl Expr {
    /// `getCanonicalForm()`.
    pub fn canonical_form(&self) -> String {
        use ExprKind::*;
        match &self.kind {
            Number(s) => big_decimal_to_string(s),
            String { value, dynamic: None } => ftl_quote(value),
            String { dynamic: Some(parts), .. } => {
                let mut sb = std::string::String::from("\"");
                for p in parts {
                    match p {
                        StringPart::Text(t) => sb.push_str(&ftl_string_literal_enc(t, '"')),
                        StringPart::Interpolation(e) => sb.push_str(&e.dump_interpolation(true, true)),
                    }
                }
                sb.push('"');
                sb
            }
            Boolean(b) => if *b { "true" } else { "false" }.into(),
            List(items) => format!("[{}]", items.iter().map(|e| e.canonical_form()).collect::<Vec<_>>().join(", ")),
            Hash(entries) => format!(
                "{{{}}}",
                entries
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k.canonical_form(), v.canonical_form()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Identifier(name) => backslash_escape_identifier(name),
            Parenthetical(e) => format!("({})", e.canonical_form()),
            Not(e) => format!("!{}", e.canonical_form()),
            UnaryPlusMinus { exp, minus } => format!("{}{}", if *minus { "-" } else { "+" }, exp.canonical_form()),
            AddConcat(l, r) => format!("{} + {}", l.canonical_form(), r.canonical_form()),
            Arithmetic { lhs, rhs, op } => {
                let sym = match op {
                    ArithmeticOp::Subtraction => '-',
                    ArithmeticOp::Multiplication => '*',
                    ArithmeticOp::Division => '/',
                    ArithmeticOp::Modulo => '%',
                };
                format!("{} {} {}", lhs.canonical_form(), sym, rhs.canonical_form())
            }
            Comparison { lhs, rhs, op } => format!("{} {} {}", lhs.canonical_form(), op, rhs.canonical_form()),
            Range { lhs, rhs, end } => {
                let sym = match end {
                    RangeEnd::Exclusive => "..<",
                    RangeEnd::Inclusive | RangeEnd::Unbound => "..",
                    RangeEnd::SizeLimited => "..*",
                };
                format!(
                    "{}{}{}",
                    lhs.canonical_form(),
                    sym,
                    rhs.as_ref().map(|r| r.canonical_form()).unwrap_or_default()
                )
            }
            And(l, r) => format!("{} && {}", l.canonical_form(), r.canonical_form()),
            Or(l, r) => format!("{} || {}", l.canonical_form(), r.canonical_form()),
            Dot { target, key } => format!("{}.{}", target.canonical_form(), backslash_escape_identifier(key)),
            DynamicKey { target, key } => format!("{}[{}]", target.canonical_form(), key.canonical_form()),
            MethodCall { target, args } => format!(
                "{}({})",
                target.canonical_form(),
                args.iter().map(|e| e.canonical_form()).collect::<Vec<_>>().join(", ")
            ),
            BuiltIn(bi) => {
                let mut s = format!("{}?{}", bi.target.canonical_form(), bi.key);
                if let (Some(args), true) = (
                    &bi.args,
                    matches!(bi.category, Category::ParseTimeParameters | Category::ParseTimeLambdaParameters),
                ) {
                    s.push('(');
                    s.push_str(&args.iter().map(|e| e.canonical_form()).collect::<Vec<_>>().join(", "));
                    s.push(')');
                }
                s
            }
            DefaultTo { lhs, rhs } => match rhs {
                None => format!("{}!", lhs.canonical_form()),
                Some(r) => format!("{}!{}", lhs.canonical_form(), r.canonical_form()),
            },
            Exists(e) => format!("{}??", e.canonical_form()),
            BuiltinVariable { name, .. } => format!(".{name}"),
            Lambda { params, body, .. } => {
                let lhs = if params.len() == 1 {
                    backslash_escape_identifier(&params[0].0)
                } else {
                    format!(
                        "({})",
                        params.iter().map(|(p, _)| backslash_escape_identifier(p)).collect::<Vec<_>>().join(", ")
                    )
                };
                format!("{} -> {}", lhs, body.canonical_form())
            }
        }
    }

    /// `Expression.isLiteral()`.
    pub fn is_literal(&self) -> bool {
        use ExprKind::*;
        match &self.kind {
            Number(_) | Boolean(_) => true,
            String { dynamic, .. } => dynamic.is_none(),
            List(items) => items.iter().all(|e| e.is_literal()),
            Hash(entries) => entries.iter().all(|(k, v)| k.is_literal() && v.is_literal()),
            Parenthetical(e) | Not(e) => e.is_literal(),
            UnaryPlusMinus { exp, .. } => exp.is_literal(),
            AddConcat(l, r) | And(l, r) | Or(l, r) => l.is_literal() && r.is_literal(),
            Arithmetic { lhs, rhs, .. } | Comparison { lhs, rhs, .. } => lhs.is_literal() && rhs.is_literal(),
            Range { lhs, rhs, .. } => lhs.is_literal() && rhs.as_ref().is_none_or(|r| r.is_literal()),
            _ => false,
        }
    }
}

impl Element {
    /// `DollarVariable.dump` / `NumericalOutput.dump` for an interpolation inside a string literal.
    pub fn dump_interpolation(&self, _canonical: bool, in_string_literal: bool) -> String {
        let enc = |s: String| if in_string_literal { ftl_string_literal_enc(&s, '"') } else { s };
        match &self.kind {
            ElementKind::Interpolation { exp, square_bracket_syntax, .. } => {
                let (open, close) = if *square_bracket_syntax { ("[=", "]") } else { ("${", "}") };
                format!("{open}{}{close}", enc(exp.canonical_form()))
            }
            ElementKind::NumericalInterpolation { exp, format, .. } => {
                let mut s = format!("#{{{}", enc(exp.canonical_form()));
                if let Some((min, max)) = format {
                    s.push_str(&format!(" ; m{min}M{max}"));
                }
                s.push('}');
                s
            }
            _ => String::new(),
        }
    }
}
