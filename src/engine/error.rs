//! `TemplateException` and its subclasses as the engine raises them: the description (`_ErrorDescriptionBuilder`,
//! with the blamed expression, its blamer and the tips), followed by the terse FTL stack trace, exactly as
//! `TemplateException.getMessage()` renders them.

use crate::ast::{Element, Expr};
use crate::engine::describe::{element_description, find_blaming, node_type_symbol_of_blamer};
use crate::lexer::jquote;

/// Stands in a model's error message for the FTL stack trace of a nested exception's `getMessage()`, which only the
/// environment knows ([`crate::engine::Environment`] fills it in).
pub const NESTED_STACK_TRACE: &str = "\u{0}nested FTL stack trace\u{0}";

/// `_CoreAPI.ERROR_MESSAGE_HR`.
pub const HR: &str = "----";

/// A `TemplateException` (or subclass): the class FreeMarker would throw and its `getMessage()`.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateError {
    /// The fully qualified exception class (`freemarker.core.InvalidReferenceException`, ...).
    pub class: String,
    /// `getMessage()`: the description, then the FTL stack trace.
    pub message: String,
    /// `getMessageWithoutStackTop()`.
    pub description: String,
    /// Where it happened (`getTemplateName()`, `getLineNumber()`, ...), `None` when not known.
    pub position: Option<Box<ErrorPosition>>,
}

/// `TemplateException`'s position (`calculatePosition`): the blamed expression's, or else the failing instruction's;
/// a `ParseException`'s for a template that doesn't parse. Columns count tabs expanded (`tab_size`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ErrorPosition {
    /// `getTemplateName()`: the name the template was got by (`None`: a nameless template). For a parse error, the
    /// source name (`ParseException.getTemplateName()`).
    pub template_name: Option<String>,
    /// `getTemplateSourceName()`: the name it was loaded from (`foo_en.ftl` for `foo.ftl` found by localized lookup).
    pub template_source_name: Option<String>,
    pub line: i32,
    pub column: i32,
    pub end_line: i32,
    pub end_column: i32,
}

impl TemplateError {
    /// Not a `TemplateException` but an unchecked Java exception a method threw (see `ModelError::unchecked`).
    pub fn is_unchecked(&self) -> bool {
        !self.class.starts_with("freemarker.")
    }
}

impl std::fmt::Display for TemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.class, self.message)
    }
}

impl std::error::Error for TemplateError {}

/// A part of a description or tip; parts that look like FTL tags (`<#if ...>`) follow the template's tag syntax.
#[derive(Debug, Clone)]
pub enum Tip {
    Text(String),
    Parts(Vec<String>),
}

impl From<&str> for Tip {
    fn from(s: &str) -> Tip {
        Tip::Text(s.to_string())
    }
}

impl From<String> for Tip {
    fn from(s: String) -> Tip {
        Tip::Text(s)
    }
}

/// `_ErrorDescriptionBuilder`.
#[derive(Debug, Clone, Default)]
pub struct Desc<'a> {
    pub parts: Vec<String>,
    pub blamed: Option<&'a Expr>,
    /// `getStartLocation()` of the blamed expression.
    pub blamed_location: Option<String>,
    /// `toString()` of the blamed expression: its source text.
    pub blamed_text: Option<String>,
    pub show_blamer: bool,
    pub tips: Vec<Tip>,
    /// A blamed expression recorded without a reference to it ([`Blame`]): whether it contains a quoted string
    /// that is only an interpolation.
    pub detached_single_interpolation: Option<bool>,
}

/// What a description needs of a blamed expression, captured when the expression is at hand, for errors that
/// models raise later (the lazy results of `?string` and `?date`).
#[derive(Debug, Clone)]
pub struct Blame {
    pub location: String,
    pub text: String,
    pub single_interpolation: bool,
}

impl Blame {
    pub fn of(e: &Expr, (location, text): (String, String)) -> Blame {
        Blame { location, text, single_interpolation: contains_single_interpolation_literal(e, 0) }
    }
}

impl<'a> Desc<'a> {
    pub fn new(text: impl Into<String>) -> Desc<'a> {
        Desc { parts: vec![text.into()], ..Default::default() }
    }

    pub fn parts(parts: Vec<String>) -> Desc<'a> {
        Desc { parts, ..Default::default() }
    }

    pub fn blame(mut self, e: &'a Expr, (location, text): (String, String)) -> Desc<'a> {
        self.blamed = Some(e);
        self.blamed_location = Some(location);
        self.blamed_text = Some(text);
        self
    }

    /// `blame` with an expression captured earlier.
    pub fn blame_detached(mut self, b: &Blame) -> Desc<'a> {
        self.blamed_location = Some(b.location.clone());
        self.blamed_text = Some(b.text.clone());
        self.detached_single_interpolation = Some(b.single_interpolation);
        self
    }

    pub fn show_blamer(mut self) -> Desc<'a> {
        self.show_blamer = true;
        self
    }

    pub fn tip(mut self, t: impl Into<Tip>) -> Desc<'a> {
        self.tips.push(t.into());
        self
    }

    /// `toString(parentElement, showTips)`; `square` is the template's actual tag syntax.
    pub fn render(&self, failing: Option<&Element>, square: bool) -> String {
        let mut sb = String::new();
        if let (Some(parent), Some(blamed), true) = (failing, self.blamed, self.show_blamer) {
            if let Some((blamer, role)) = find_blaming(parent, blamed) {
                let nss = node_type_symbol_of_blamer(&blamer);
                let q = if nss.contains('"') { '`' } else { '"' };
                sb.push_str(&format!("For {q}{nss}{q} {role}: "));
            }
        }
        let template_known = self.blamed.is_some() || self.detached_single_interpolation.is_some() || square;
        for p in &self.parts {
            sb.push_str(&tag_syntax(p, template_known && square));
        }
        let mut extra_tip = None;
        if self.blamed.is_some() || self.detached_single_interpolation.is_some() {
            while sb.ends_with(|c: char| c.is_whitespace()) {
                sb.pop();
            }
            let last = sb.chars().last();
            if last.is_some() {
                sb.push('\n');
            }
            if last != Some(':') {
                sb.push_str("The blamed expression:\n");
            }
            let text = self.blamed_text.clone().unwrap_or_else(|| self.blamed.unwrap().canonical_form());
            let canonical = text.replace("\r\n", "\n").replace('\r', "\n");
            for (i, line) in canonical.split('\n').enumerate() {
                sb.push_str(if i == 0 { "==> " } else { "\n    " });
                sb.push_str(line);
            }
            sb.push_str("  [");
            sb.push_str(self.blamed_location.as_deref().unwrap_or(""));
            sb.push(']');
            let single = match self.blamed {
                Some(blamed) => contains_single_interpolation_literal(blamed, 0),
                None => self.detached_single_interpolation == Some(true),
            };
            if single {
                extra_tip = Some(Tip::Text(
                    "It has been noticed that you are using ${...} as the sole content of a quoted string. That does \
                     nothing but forcably converts the value inside ${...} to string (as it inserts it into the \
                     enclosing string). If that's not what you meant, just remove the quotation marks, ${ and }; you \
                     don't need them. If you indeed wanted to convert to string, use myExpression?string instead."
                        .into(),
                ));
            }
        }
        let mut tips: Vec<&Tip> = self.tips.iter().collect();
        if let Some(t) = &extra_tip {
            tips.push(t);
        }
        if !tips.is_empty() {
            sb.push_str("\n\n");
            for (i, t) in tips.iter().enumerate() {
                if i != 0 {
                    sb.push('\n');
                }
                sb.push_str(HR);
                sb.push('\n');
                sb.push_str("Tip: ");
                match t {
                    Tip::Text(s) => sb.push_str(s),
                    Tip::Parts(ps) => {
                        for p in ps {
                            sb.push_str(&tag_syntax(p, template_known && square));
                        }
                    }
                }
            }
            sb.push('\n');
            sb.push_str(HR);
        }
        sb
    }
}

/// `appendParts`: an FTL-tag-looking part shown in square-bracket syntax when the template uses it.
fn tag_syntax(p: &str, square: bool) -> String {
    let b = p.as_bytes();
    if square
        && b.len() > 4
        && b[0] == b'<'
        && (b[1] == b'#' || b[1] == b'@' || (b[1] == b'/' && (b[2] == b'#' || b[2] == b'@')))
        && b[b.len() - 1] == b'>'
    {
        format!("[{}]", &p[1..p.len() - 1])
    } else {
        p.to_string()
    }
}

fn contains_single_interpolation_literal(e: &Expr, depth: usize) -> bool {
    if depth > 20 {
        return false;
    }
    if let crate::ast::ExprKind::String { dynamic: Some(parts), .. } = &e.kind {
        if parts.len() == 1 && matches!(parts[0], crate::ast::StringPart::Interpolation(_)) {
            return true;
        }
    }
    crate::engine::describe::expr_params(e).iter().any(|(_, p)| contains_single_interpolation_literal(p, depth + 1))
}

/// One entry of the FTL instruction stack: the element, its template's source name, and the macro or function it
/// is in (`getEnclosingMacro`).
#[derive(Debug, Clone)]
pub struct StackEntry {
    pub description: String,
    pub location: String,
    pub is_body_instruction: bool,
    pub shown: bool,
}

/// `_MessageUtil.shorten`.
pub fn shorten(s: &str, max: usize) -> String {
    let max = max.max(5);
    let mut truncated = false;
    let mut s: String = s.to_string();
    if let Some(i) = s.find('\n') {
        s.truncate(i);
        truncated = true;
    }
    if let Some(i) = s.find('\r') {
        s.truncate(i);
        truncated = true;
    }
    if s.encode_utf16().count() > max {
        let cut: String = char_prefix_utf16(&s, max - 3);
        s = cut;
        truncated = true;
    }
    if !truncated {
        return s;
    }
    if s.ends_with('.') {
        if s.ends_with("..") { if s.ends_with("...") { s } else { s + "." } } else { s + ".." }
    } else {
        s + "..."
    }
}

fn char_prefix_utf16(s: &str, units: usize) -> String {
    let mut n = 0;
    let mut out = String::new();
    for c in s.chars() {
        let l = c.len_utf16();
        if n + l > units {
            break;
        }
        n += l;
        out.push(c);
    }
    out
}

/// `_MessageUtil.formatLocation*`: `in template "x.ftl" [in macro "m"] at line L, column C`.
pub fn location(source_name: Option<&str>, macro_name: Option<(&str, bool)>, line: i32, column: i32) -> String {
    let template = match source_name {
        _ if line < 0 => "?eval-ed string".into(),
        Some(n) => format!("template {}", jquote_no_xss(n)),
        None => "nameless template".into(),
    };
    let macro_name = if line < 0 { None } else { macro_name };
    let line = crate::error::display_line(line);
    let mac = match macro_name {
        Some((n, f)) => format!(" in {} {}", if f { "function" } else { "macro" }, jquote(n)),
        None => String::new(),
    };
    format!("in {template}{mac} at line {line}, column {column}")
}

/// `StringUtil.jQuoteNoXSS`.
pub fn jquote_no_xss(s: &str) -> String {
    let q = jquote(s);
    q.replace('<', "\\u003C")
}

/// `Environment.outputInstructionStack(snapshot, terseMode = true, w)` as `getMessage()` uses it.
pub fn render_stack(stack: &[StackEntry]) -> String {
    const LIMIT: usize = 10;
    let total = stack.len();
    let to_print = if total <= LIMIT { total } else { LIMIT - 1 };
    let hide_nesting = to_print < total;
    let mut nesting_hidden = 0;
    let mut trailing_hidden = 0;
    let mut printed = 0;
    let mut w = String::new();
    for i in 0..total {
        let e = &stack[i];
        let nesting = (i > 0 && e.is_body_instruction) || (i > 1 && stack[i - 1].is_body_instruction);
        if printed < to_print {
            if !nesting || !hide_nesting {
                w.push_str(if i == 0 {
                    "\t- Failed at: "
                } else if nesting {
                    "\t~ Reached through: "
                } else {
                    "\t- Reached through: "
                });
                w.push_str(&shorten(&e.description, 40));
                w.push_str("  [");
                w.push_str(&e.location);
                w.push_str("]\n");
                printed += 1;
            } else {
                nesting_hidden += 1;
            }
        } else {
            trailing_hidden += 1;
        }
    }
    let mut closing = false;
    if trailing_hidden > 0 {
        w.push_str(&format!("\t... (Had {} more, hidden for tersenes)", trailing_hidden + nesting_hidden));
        closing = true;
    }
    if nesting_hidden > 0 {
        w.push(if closing { ' ' } else { '\t' });
        w.push_str(&format!("(Hidden {nesting_hidden} \"~\" lines for terseness)\n"));
        closing = true;
    }
    if closing {
        w.push('\n');
    }
    w
}

/// Builds the exception: `description` rendered against the failing (top) element, then the stack trace.
pub fn build(class: &str, description: String, stack: &[StackEntry]) -> TemplateError {
    let message = if stack.is_empty() {
        description.clone()
    } else {
        format!("{description}\n\n{HR}\nFTL stack trace (\"~\" means nesting-related):\n{}{HR}", render_stack(stack))
    };
    TemplateError { class: class.to_string(), message, description, position: None }
}

/// The element's `getDescription()` for the stack trace.
pub fn describe(e: &Element) -> String {
    element_description(e)
}
