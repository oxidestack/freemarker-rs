//! The built-ins (`?name`), dispatched on the built-in's snake_case name as FreeMarker 2.3.32 implements them at
//! `incompatible_improvements` 2.3.0.

use std::rc::Rc;

use crate::ast::{BuiltIn, BuiltInBinding, Expr, ExprKind, OutputFormat};
use crate::engine::error::{Desc, Tip};
use crate::engine::eval::{CmpOp, CollSeq, collator_compare};
use crate::engine::{Environment, Flow, R, StringOrMarkup, a_or_an, macro_of, regex};
use crate::lexer::jquote;
use crate::model::*;
use crate::number::{self, Number, SimpleDecimalFormat};

/// `fooBar` → `foo_bar`.
fn snake(key: &str) -> String {
    let mut s = String::with_capacity(key.len() + 4);
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            s.push('_');
            s.push(c.to_ascii_lowercase());
        } else {
            s.push(c);
        }
    }
    s
}

fn method(class: &'static str, f: impl Fn(Args) -> ModelResult<Option<Model>> + 'static) -> Model {
    Rc::new(FnMethod { class, f: Box::new(f) })
}

/// `checkMethodArgCount`.
pub(crate) fn check_arg_count(name: &str, args: &Args, min: usize, max: usize) -> ModelResult<()> {
    arg_count(name, args, min, max)
}

pub(crate) fn arg_count(name: &str, args: &Args, min: usize, max: usize) -> ModelResult<()> {
    let n = args.len();
    if n < min || n > max {
        let mut d = format!("{name}(");
        if max != 0 {
            d.push_str("...");
        }
        d.push_str(") expects ");
        if min == max {
            if max == 0 {
                d.push_str("no");
            } else {
                d.push_str(&max.to_string());
            }
        } else if max - min == 1 {
            d.push_str(&format!("{min} or {max}"));
        } else if max == usize::MAX {
            d.push_str(&format!("{min} or more (unlimited)"));
        } else {
            d.push_str(&format!("{min} to {max}"));
        }
        d.push_str(" argument");
        if max > 1 {
            d.push('s');
        }
        d.push_str(" but has received ");
        if n == 0 {
            d.push_str("none");
        } else {
            d.push_str(&n.to_string());
        }
        d.push('.');
        return Err(ModelError::core(d));
    }
    Ok(())
}

/// `_MessageUtil.newMethodArgUnexpectedTypeException`.
pub(crate) fn method_arg_type_error(name: &str, idx: usize, expected: &str, arg: Option<&Model>) -> ModelError {
    arg_type_error(name, idx, expected, arg)
}

fn arg_type_error(name: &str, idx: usize, expected: &str, arg: Option<&Model>) -> ModelError {
    ModelError::core(format!(
        "{name}(...) expects {} as argument #{}, but received {}.",
        a_or_an(expected),
        idx + 1,
        a_or_an(&ftl_type_description(arg.map(|m| m.as_ref())))
    ))
}

/// `getStringMethodArg`.
fn string_arg(name: &str, args: &Args, idx: usize) -> ModelResult<String> {
    let a = args[idx].as_ref();
    match a.and_then(|m| m.as_scalar()) {
        Some(s) => Ok(s.get_as_string()?.unwrap_or_default()),
        None => Err(arg_type_error(name, idx, "string", a)),
    }
}

fn opt_string_arg(name: &str, args: &Args, idx: usize) -> ModelResult<Option<String>> {
    if idx >= args.len() {
        return Ok(None);
    }
    string_arg(name, args, idx).map(Some)
}

fn number_arg(name: &str, args: &Args, idx: usize) -> ModelResult<Number> {
    let a = args[idx].as_ref();
    match a.and_then(|m| m.as_number()) {
        Some(n) => n.get_as_number(),
        None => Err(arg_type_error(name, idx, "number", a)),
    }
}

/// `Expression.isEmpty(model)`.
pub fn is_empty(m: Option<&Model>) -> ModelResult<bool> {
    let Some(m) = m else { return Ok(true) };
    if let Some(b) = m.bean_is_empty() {
        return b;
    }
    if let Some(s) = m.as_sequence() {
        return Ok(s.size()? == 0);
    }
    if let Some(s) = m.as_scalar() {
        return Ok(s.get_as_string()?.is_none_or(|s| s.is_empty()));
    }
    if let Some(mo) = m.as_markup() {
        return Ok(mo.is_empty());
    }
    if let Some(c) = m.as_collection() {
        return c.has_no_next();
    }
    if let Some(h) = m.as_hash() {
        return h.is_empty();
    }
    if m.as_number().is_some() || m.as_date().is_some() || m.as_boolean().is_some() {
        return Ok(false);
    }
    Ok(true)
}

/// Java's `String.toUpperCase()`/`toLowerCase()` in the en_US locale.
fn upper(s: &str) -> String {
    s.to_uppercase()
}
fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// `String.toUpperCase(locale)`: the root mapping plus `ConditionalSpecialCasing`'s locale rules for Turkish and
/// Azeri (`i` to U+0130) and Lithuanian (U+0307 after a soft-dotted letter dropped).
fn upper_in(s: &str, locale: &java_compat::text::Locale) -> String {
    match locale.language() {
        "tr" | "az" => {
            if !s.contains('i') {
                return upper(s);
            }
            s.split('i').map(upper).collect::<Vec<_>>().join("\u{130}")
        }
        "lt" => {
            let chars: Vec<char> = s.chars().collect();
            let mut out = String::new();
            for (i, &c) in chars.iter().enumerate() {
                if c == '\u{307}' && after_soft_dotted(&chars, i) {
                    continue;
                }
                out.extend(c.to_uppercase());
            }
            out
        }
        _ => upper(s),
    }
}

/// `String.toLowerCase(locale)`: the root mapping plus `ConditionalSpecialCasing`'s locale rules for Turkish and
/// Azeri (U+0130 to `i`, `I` to U+0131 unless a U+0307 follows, which is then dropped) and Lithuanian (U+0307 kept on
/// `i`, `j`, `į` before accents above, and on `ì`, `í`, `ĩ`).
fn lower_in(s: &str, locale: &java_compat::text::Locale) -> String {
    let special = |c: char| match locale.language() {
        "tr" | "az" => matches!(c, 'I' | '\u{130}' | '\u{307}'),
        "lt" => matches!(c, 'I' | 'J' | '\u{12e}' | '\u{cc}' | '\u{cd}' | '\u{128}'),
        _ => false,
    };
    if !s.chars().any(special) {
        return lower(s);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut run = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let mapped: Option<&str> = match (locale.language(), c) {
            ("tr" | "az", '\u{130}') => Some("i"),
            ("tr" | "az", '\u{307}') if after_capital_i(&chars, i) => Some(""),
            ("tr" | "az", 'I') if !before_dot(&chars, i) => Some("\u{131}"),
            ("lt", 'I') if more_above(&chars, i) => Some("i\u{307}"),
            ("lt", 'J') if more_above(&chars, i) => Some("j\u{307}"),
            ("lt", '\u{12e}') if more_above(&chars, i) => Some("\u{12f}\u{307}"),
            ("lt", '\u{cc}') => Some("i\u{307}\u{300}"),
            ("lt", '\u{cd}') => Some("i\u{307}\u{301}"),
            ("lt", '\u{128}') => Some("i\u{307}\u{303}"),
            _ => None,
        };
        match mapped {
            Some(m) => {
                out.push_str(&lower(&run));
                run.clear();
                out.push_str(m);
            }
            None => run.push(c),
        }
    }
    out.push_str(&lower(&run));
    out
}

fn combining_class(c: char) -> u8 {
    unicode_normalization::char::canonical_combining_class(c)
}

/// `isAfterI`: the last preceding base character (or one of class 230) is `I`.
fn after_capital_i(chars: &[char], i: usize) -> bool {
    for &c in chars[..i].iter().rev() {
        if c == 'I' {
            return true;
        }
        let cc = combining_class(c);
        if cc == 0 || cc == 230 {
            return false;
        }
    }
    false
}

/// `isAfterSoftDotted`.
fn after_soft_dotted(chars: &[char], i: usize) -> bool {
    for &c in chars[..i].iter().rev() {
        if is_soft_dotted(c) {
            return true;
        }
        let cc = combining_class(c);
        if cc == 0 || cc == 230 {
            return false;
        }
    }
    false
}

/// `isMoreAbove`: a following character of combining class 230 before the next base character.
fn more_above(chars: &[char], i: usize) -> bool {
    for &c in &chars[i + 1..] {
        match combining_class(c) {
            230 => return true,
            0 => return false,
            _ => {}
        }
    }
    false
}

/// `isBeforeDot`: U+0307 follows, with only characters of classes other than 0 and 230 between.
fn before_dot(chars: &[char], i: usize) -> bool {
    for &c in &chars[i + 1..] {
        if c == '\u{307}' {
            return true;
        }
        let cc = combining_class(c);
        if cc == 0 || cc == 230 {
            return false;
        }
    }
    false
}

/// Unicode's `Soft_Dotted` property (PropList.txt), BMP part.
fn is_soft_dotted(c: char) -> bool {
    matches!(
        c,
        'i' | 'j'
            | '\u{12f}'
            | '\u{249}'
            | '\u{268}'
            | '\u{29d}'
            | '\u{2b2}'
            | '\u{3f3}'
            | '\u{456}'
            | '\u{458}'
            | '\u{1d62}'
            | '\u{1d96}'
            | '\u{1da4}'
            | '\u{1da8}'
            | '\u{1e2d}'
            | '\u{1ecb}'
            | '\u{2071}'
            | '\u{2148}'
            | '\u{2149}'
            | '\u{2c7c}'
    )
}

/// `Character.isWhitespace`-based trimming as `String.trim()` (chars <= ' ').
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `StringUtil.javaStringEnc`.
pub(crate) fn java_string_enc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// `StringUtil.jsStringEnc(s, compatibility, quotation)`: `js` and `json` are the compatibility's
/// `javaScriptCompatible`/`jsonCompatible`; `quotation` is `Some('"')`, `Some('\'')` or `None`.
pub fn js_string_enc_full(s: &str, js: bool, json: bool, quotation: Option<char>) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    let ln = units.len();
    let mut out: Vec<u16> = Vec::with_capacity(ln + 8);
    if let Some(q) = quotation {
        out.push(q as u16);
    }
    const NO: u16 = 0;
    const HEX: u16 = 1;
    const BACKSLASH: u16 = 2;
    let hex = |d: u16| -> u16 { b"0123456789ABCDEF"[d as usize] as u16 };
    for i in 0..ln {
        let c = units[i];
        let common =
            (c > b'>' as u16 && c < 0x7f && c != b'\\' as u16) || c == b' ' as u16 || (0xa0..0x2028).contains(&c);
        let esc: u16 = if common {
            NO
        } else if c <= 0x1f {
            match c {
                0x0a => b'n' as u16,
                0x0d => b'r' as u16,
                0x0c => b'f' as u16,
                0x08 => b'b' as u16,
                0x09 => b't' as u16,
                _ => HEX,
            }
        } else if c == b'"' as u16 {
            if quotation == Some('\'') { NO } else { BACKSLASH }
        } else if c == b'\'' as u16 {
            if !js || quotation == Some('"') {
                NO
            } else if json {
                HEX
            } else {
                BACKSLASH
            }
        } else if c == b'\\' as u16 {
            BACKSLASH
        } else if c == b'/' as u16 && ((i == 0 && quotation.is_none()) || (i != 0 && units[i - 1] == b'<' as u16)) {
            BACKSLASH
        } else if c == b'>' as u16 {
            let dangerous = if quotation.is_some() && i < 2 {
                false
            } else if i == 0 {
                true
            } else {
                let prev = units[i - 1];
                if prev == b']' as u16 || prev == b'-' as u16 { i == 1 || units[i - 2] == prev } else { false }
            };
            if !dangerous {
                NO
            } else if json {
                HEX
            } else {
                BACKSLASH
            }
        } else if c == b'<' as u16 {
            let dangerous = if i == ln - 1 {
                quotation.is_none()
            } else {
                let n = units[i + 1];
                n == b'!' as u16 || n == b'?' as u16
            };
            if dangerous { HEX } else { NO }
        } else if (0x7f..=0x9f).contains(&c) || c == 0x2028 || c == 0x2029 {
            HEX
        } else {
            NO
        };
        match esc {
            NO => out.push(c),
            HEX => {
                out.push(b'\\' as u16);
                if !json && c < 0x100 {
                    out.extend([b'x' as u16, hex(c >> 4), hex(c & 0xf)]);
                } else {
                    out.extend([
                        b'u' as u16,
                        hex((c >> 12) & 0xf),
                        hex((c >> 8) & 0xf),
                        hex((c >> 4) & 0xf),
                        hex(c & 0xf),
                    ]);
                }
            }
            BACKSLASH => out.extend([b'\\' as u16, c]),
            e => out.extend([b'\\' as u16, e]),
        }
    }
    if let Some(q) = quotation {
        out.push(q as u16);
    }
    String::from_utf16_lossy(&out)
}

/// `?js_string` (`JAVA_SCRIPT`) / `?json_string` (`JSON`).
pub fn js_string_enc(s: &str, json: bool) -> String {
    if json { js_string_enc_full(s, false, true, None) } else { js_string_enc_full(s, true, false, None) }
}

/// What `?c` does to a string: `jsStringEnc(s, JAVA_SCRIPT_OR_JSON, QUOTATION_MARK)`.
pub fn c_string(s: &str) -> String {
    js_string_enc_full(s, true, true, Some('"'))
}

/// `StringUtil.capitalize`: the first letter of each word (white-space separated) upper-cased.
fn capitalize(s: &str) -> String {
    let mut out = String::new();
    let mut at_word_start = true;
    for c in s.chars() {
        if c.is_whitespace() {
            at_word_start = true;
            out.push(c);
        } else if at_word_start {
            out.extend(c.to_uppercase());
            at_word_start = false;
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn utf16_sub(s: &str, from: usize, to: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().collect();
    String::from_utf16_lossy(&u[from..to])
}

fn utf16_index_of(s: &str, needle: &str, from: usize) -> Option<usize> {
    let h: Vec<u16> = s.encode_utf16().collect();
    let n: Vec<u16> = needle.encode_utf16().collect();
    if n.is_empty() {
        return Some(from.min(h.len()));
    }
    if n.len() > h.len() {
        return None;
    }
    (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()] == n[..])
}

fn utf16_last_index_of(s: &str, needle: &str, from: usize) -> Option<usize> {
    let h: Vec<u16> = s.encode_utf16().collect();
    let n: Vec<u16> = needle.encode_utf16().collect();
    if n.len() > h.len() {
        return None;
    }
    let start = from.min(h.len() - n.len());
    (0..=start).rev().find(|&i| h[i..i + n.len()] == n[..])
}

/// `StringUtil.split(s, sep, caseInsensitive)`.
fn split(s: &str, sep: &str, ci: bool) -> Vec<String> {
    let conv = if ci { lower(s) } else { s.to_string() };
    let sepc = if ci { lower(sep) } else { sep.to_string() };
    let sl = utf16_len(s);
    if sep.is_empty() {
        return s.encode_utf16().map(|u| String::from_utf16_lossy(&[u])).collect();
    }
    let seplen = utf16_len(sep);
    let mut res = Vec::new();
    let mut next = 0;
    while next <= sl {
        let end = utf16_index_of(&conv, &sepc, next).unwrap_or(sl);
        res.push(utf16_sub(s, next, end));
        next = end + seplen;
    }
    res
}

/// `StringUtil.replace(text, sub, repl, caseInsensitive, firstOnly)`.
fn replace(text: &str, sub: &str, repl: &str, ci: bool, first_only: bool) -> String {
    let tl = utf16_len(text);
    let sl = utf16_len(sub);
    if sl == 0 {
        // FreeMarker inserts repl around every character.
        let mut out = String::new();
        if first_only {
            return format!("{repl}{text}");
        }
        out.push_str(repl);
        for u in text.encode_utf16() {
            out.push_str(&String::from_utf16_lossy(&[u]));
            out.push_str(repl);
        }
        return out;
    }
    let conv = if ci { lower(text) } else { text.to_string() };
    let subc = if ci { lower(sub) } else { sub.to_string() };
    let mut out = String::new();
    let mut from = 0;
    while let Some(i) = utf16_index_of(&conv, &subc, from) {
        out.push_str(&utf16_sub(text, from, i));
        out.push_str(repl);
        from = i + sl;
        if first_only {
            break;
        }
    }
    out.push_str(&utf16_sub(text, from, tl));
    out
}

/// `RegexpHelper.RE_FLAG_REGEXP` / `RE_FLAG_FIRST_ONLY`: FreeMarker's flags, above the `Pattern` flags.
const RE_FLAG_REGEXP: u64 = 0x1_0000_0000;
const RE_FLAG_FIRST_ONLY: u64 = 0x2_0000_0000;

/// `RegexpHelper.parseFlagString`. FreeMarker only logs an unknown flag (a warning on `freemarker.runtime`), as it
/// does the flags `?matches` and the non-regular-expression `?replace`/`?split` ignore; this port doesn't log them.
fn parse_flags(s: &str) -> u64 {
    s.chars()
        .map(|c| match c {
            'i' => regex::CASE_INSENSITIVE as u64,
            'm' => regex::MULTILINE as u64,
            'c' => regex::COMMENTS as u64,
            's' => regex::DOTALL as u64,
            'r' => RE_FLAG_REGEXP,
            'f' => RE_FLAG_FIRST_ONLY,
            _ => 0,
        })
        .fold(0, |a, b| a | b)
}

fn has_flag(flags: u64, flag: u32) -> bool {
    flags & flag as u64 != 0
}

/// `RegexpHelper.checkOnlyHasNonRegexpFlags(key, flags, true)`; `m` is `?` + the built-in's name.
fn check_only_non_regexp_flags(m: &str, flags: u64) -> ModelResult<()> {
    let flag = if has_flag(flags, regex::MULTILINE) {
        "m"
    } else if has_flag(flags, regex::DOTALL) {
        "s"
    } else if has_flag(flags, regex::COMMENTS) {
        "c"
    } else {
        return Ok(());
    };
    Err(ModelError::core(format!("{m} doesn't support the \"{flag}\" flag without the \"r\" flag.")))
}

/// `RegexpHelper.getPattern(patternString, (int) flags)`.
fn get_pattern(pattern: &str, flags: u64) -> ModelResult<std::sync::Arc<regex::Pattern>> {
    regex::Pattern::get(pattern, flags as u32)
        .map_err(|e| ModelError::core(format!("Malformed regular expression: {}", e.message())))
}

/// `Matcher.find(from)` with `from` past the end.
fn illegal_start_index() -> ModelError {
    ModelError::unchecked("java.lang.IndexOutOfBoundsException", "Illegal start index")
}

/// `matcher.find()`, then `matcher.find(matcher.start() + 1)` while it finds one: the last match a search started
/// one character after the previous match's start finds (`?keep_before_last`/`?keep_after_last`).
fn find_last(p: &regex::Pattern, s: &str) -> ModelResult<Option<regex::Match>> {
    let Some(mut m) = p.find_at(s, 0)? else { return Ok(None) };
    loop {
        let from = regex::next_char(s, m.start());
        if from > s.len() {
            return Err(illegal_start_index());
        }
        match p.find_at(s, from)? {
            Some(n) => m = n,
            None => return Ok(Some(m)),
        }
    }
}

/// A `TemplateMethodModel` (not `...Ex`): its arguments arrive as strings.
struct StringsMethod {
    class: &'static str,
    #[allow(clippy::type_complexity)]
    f: Box<dyn Fn(Args) -> ModelResult<Option<Model>>>,
}

fn strings_method(class: &'static str, f: impl Fn(Args) -> ModelResult<Option<Model>> + 'static) -> Model {
    Rc::new(StringsMethod { class, f: Box::new(f) })
}

impl TemplateModel for StringsMethod {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for StringsMethod {
    fn wants_strings(&self) -> bool {
        true
    }
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        (self.f)(args)
    }
}

/// `RegexMatchModel`, the result of `?matches`: a boolean (whether the entire input matches), and the sequence of
/// the matches `find()` finds one after the other.
struct RegexMatch {
    pattern: std::sync::Arc<regex::Pattern>,
    input: String,
    entire: std::cell::RefCell<Option<Option<regex::Match>>>,
    parts: std::cell::RefCell<Option<Vec<Option<Model>>>>,
}

impl RegexMatch {
    fn entire(&self) -> ModelResult<Option<regex::Match>> {
        if let Some(m) = self.entire.borrow().as_ref() {
            return Ok(m.clone());
        }
        let m = self.pattern.matches(&self.input)?;
        *self.entire.borrow_mut() = Some(m.clone());
        Ok(m)
    }

    fn parts(&self) -> ModelResult<Vec<Option<Model>>> {
        if let Some(p) = self.parts.borrow().as_ref() {
            return Ok(p.clone());
        }
        let parts: Vec<Option<Model>> = self
            .pattern
            .find_all(&self.input)?
            .into_iter()
            .map(|m| {
                let groups = (0..=self.pattern.group_count())
                    .map(|i| m.group(&self.input, i).map(SimpleScalar::model))
                    .collect();
                let text = self.input[m.start()..m.end()].to_string();
                Some(Rc::new(MatchWithGroups { text, groups: SimpleSequence::model(groups) }) as Model)
            })
            .collect();
        *self.parts.borrow_mut() = Some(parts.clone());
        Ok(parts)
    }

    /// `getGroups()`: the groups of the entire-input match.
    fn groups(&self) -> ModelResult<Model> {
        Ok(Rc::new(EntireMatchGroups {
            input: self.input.clone(),
            m: self.entire()?,
            count: self.pattern.group_count(),
        }))
    }
}

impl TemplateModel for RegexMatch {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForStringsRegexp$RegexMatchModel"
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl BooleanModel for RegexMatch {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(self.entire()?.is_some())
    }
}

impl SequenceModel for RegexMatch {
    fn size(&self) -> ModelResult<usize> {
        Ok(self.parts()?.len())
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        Ok(self.parts()?.get(index).cloned().flatten())
    }
}

impl CollectionModel for RegexMatch {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        self.parts()
    }
}

/// `RegexMatchModel.MatchWithGroups`: one match, a string, with its groups (`null` for a group that took no part).
struct MatchWithGroups {
    text: String,
    groups: Model,
}

impl TemplateModel for MatchWithGroups {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForStringsRegexp$RegexMatchModel$MatchWithGroups"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl ScalarModel for MatchWithGroups {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(self.text.clone()))
    }
}

/// The groups of an entire-input match (`new SimpleScalar(matcher.group(i))`: "" for a group that took no part);
/// reading one when the input didn't match fails as `Matcher.group` does.
struct EntireMatchGroups {
    input: String,
    m: Option<regex::Match>,
    count: usize,
}

impl TemplateModel for EntireMatchGroups {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForStringsRegexp$RegexMatchModel$1"
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
}

impl SequenceModel for EntireMatchGroups {
    fn size(&self) -> ModelResult<usize> {
        Ok(self.count + 1)
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        match &self.m {
            Some(m) if index <= self.count => {
                Ok(Some(SimpleScalar::model(m.group(&self.input, index).unwrap_or_default())))
            }
            _ => Err(ModelError::core("Failed to read regular expression match group")),
        }
    }
}

/// Coerces a built-in's target to string (`getTargetString`): strings, and numbers/booleans as `${}` would print them.
fn target_string(env: &mut Environment, bi: &BuiltIn) -> R<String> {
    let v = env.eval(&bi.target)?;
    env.coerce_to_plain_text(v.as_ref(), &bi.target)
}

fn target_sequence(env: &mut Environment, bi: &BuiltIn) -> R<Model> {
    let v = env.eval(&bi.target)?;
    match &v {
        Some(m) if m.as_sequence().is_some() => Ok(m.clone()),
        _ => {
            Err(env.unexpected_type("freemarker.core.NonSequenceException", &bi.target, v.as_ref(), "sequence", vec![]))
        }
    }
}

/// [`target_sequence_or_collection`] for a built-in that enables lazily generated results on its target
/// (`?join`, `?seq_contains`, `?seq_index_of`, `?seq_last_index_of`, `?sequence`, `?min`, `?max`): a lazy target's
/// elements are generated now.
fn target_listable_items(env: &mut Environment, bi: &BuiltIn) -> R<Vec<Option<Model>>> {
    target_listable_items_of(env, bi, false)
}

/// [`target_listable_items`]; `check_unbounded`: the built-in takes the collection side of a value that is both
/// (`?join`, `?min`, `?max`), and refuses an endless range there (`checkNotRightUnboundedNumericalRange`).
fn target_listable_items_of(env: &mut Environment, bi: &BuiltIn, check_unbounded: bool) -> R<Vec<Option<Model>>> {
    if crate::engine::streams::stream_builtin(&bi.target).is_some() {
        if let crate::engine::streams::Listable::Lazy(mut l) = env.eval_listable(&bi.target)? {
            return env.lazy_collect(&mut l);
        }
    }
    let v = env.eval(&bi.target)?;
    if check_unbounded && v.as_ref().is_some_and(crate::engine::eval::RangeModel::is_listable_right_unbounded) {
        return Err(env.model_error(ModelError::core(
            "The input sequence is a right-unbounded numerical range, thus, it's infinitely long, and can't processed \
             with this built-in."
                .to_string(),
        )));
    }
    sequence_or_collection_items(env, bi, v)
}

fn target_sequence_or_collection(env: &mut Environment, bi: &BuiltIn) -> R<Vec<Option<Model>>> {
    let v = env.eval(&bi.target)?;
    sequence_or_collection_items(env, bi, v)
}

fn sequence_or_collection_items(env: &mut Environment, bi: &BuiltIn, v: Option<Model>) -> R<Vec<Option<Model>>> {
    match &v {
        Some(m) if m.as_sequence().is_some() => seq_items(env, m),
        Some(m) if m.as_collection().is_some() => m.as_collection().unwrap().items().map_err(|e| env.model_error(e)),
        _ => Err(env.unexpected_type(
            "freemarker.core.NonSequenceOrCollectionException",
            &bi.target,
            v.as_ref(),
            "sequence or collection",
            vec![],
        )),
    }
}

fn seq_items(env: &Environment, m: &Model) -> R<Vec<Option<Model>>> {
    let s = m.as_sequence().unwrap();
    let n = s.size().map_err(|e| env.model_error(e))?;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        v.push(s.get(i).map_err(|e| env.model_error(e))?);
    }
    Ok(v)
}

fn target_number(env: &mut Environment, bi: &BuiltIn) -> R<Number> {
    env.eval_to_number(&bi.target)
}

fn string_result(s: impl Into<String>) -> R<Option<Model>> {
    Ok(Some(SimpleScalar::model(s)))
}

fn bool_result(b: bool) -> R<Option<Model>> {
    Ok(Some(BooleanValue::model(b)))
}

/// `?string` of a number / string / boolean: a scalar that is also a method taking a format.
struct StringBiResult {
    /// The string with the default format (`Err`: the exception `getAsString` throws).
    plain: ModelResult<String>,
    kind: StringBiKind,
}

enum StringBiKind {
    /// `NumberFormatter`: the number, the environment's locale, the `?string` expression and its target, which its
    /// errors blame.
    Number(
        Number,
        java_compat::text::Locale,
        crate::engine::numfmt::CFormat,
        u32,
        crate::engine::error::Blame,
        crate::engine::error::Blame,
    ),
    Boolean(bool),
}

impl TemplateModel for StringBiResult {
    fn class_name(&self) -> &str {
        match self.kind {
            StringBiKind::Number(..) => "freemarker.core.BuiltInsForMultipleTypes$stringBI$NumberFormatter",
            StringBiKind::Boolean(_) => "freemarker.core.BuiltInsForMultipleTypes$stringBI$BooleanFormatter",
        }
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        match self.kind {
            StringBiKind::Number(..) => Some(self),
            StringBiKind::Boolean(_) => None,
        }
    }
}

/// `NumberFormatter.get(key)`: `x?string["0.00"]`.
impl HashModel for StringBiResult {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        match &self.kind {
            StringBiKind::Number(n, l, c, ici, b, t) => {
                format_number_string(n, key, l, *c, *ici, b, t).map(|s| Some(SimpleScalar::model(s)))
            }
            StringBiKind::Boolean(_) => Ok(None),
        }
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

impl ScalarModel for StringBiResult {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        self.plain.clone().map(Some)
    }
}

impl MethodModel for StringBiResult {
    /// `NumberFormatter` and `BooleanFormatter` are `TemplateMethodModel`s: their arguments arrive as strings.
    fn wants_strings(&self) -> bool {
        true
    }
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        match &self.kind {
            StringBiKind::Boolean(b) => {
                arg_count("?string", &args, 2, 2)?;
                let t = string_arg("?string", &args, 0)?;
                let f = string_arg("?string", &args, 1)?;
                Ok(Some(SimpleScalar::model(if *b { t } else { f })))
            }
            StringBiKind::Number(n, l, c, ici, b, t) => {
                arg_count("?string", &args, 1, 1)?;
                let pattern = string_arg("?string", &args, 0)?;
                format_number_string(n, &pattern, l, *c, *ici, b, t).map(|s| Some(SimpleScalar::model(s)))
            }
        }
    }
}

/// `BuiltInsForStringsMisc.absolute_template_nameBI`'s result: as a string, the path made absolute against the
/// template the built-in is in (`env.rootBasedToAbsoluteTemplateName(env.toFullTemplateName(base, path))`); as a
/// method, against the base name given. `TemplateNameFormat.DEFAULT_2_3_0` never finds a name malformed here.
struct AbsoluteTemplateNameResult {
    path: String,
    /// `getTemplate().getName()`: `None` for a nameless template.
    base: Option<String>,
    /// `isClassicCompatible()`: `toFullTemplateName` returns the path as it is.
    classic: bool,
}

impl AbsoluteTemplateNameResult {
    fn resolve_path(&self, base_path: Option<&str>) -> String {
        let full = match base_path {
            Some(b) if !self.classic => crate::engine::template_name::to_root_based_name(b, &self.path),
            _ => self.path.clone(),
        };
        crate::engine::template_name::root_based_name_to_absolute_name(&full)
    }
}

impl TemplateModel for AbsoluteTemplateNameResult {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForStringsMisc$absolute_template_nameBI$AbsoluteTemplateNameResult"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl ScalarModel for AbsoluteTemplateNameResult {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(self.resolve_path(self.base.as_deref())))
    }
}

impl MethodModel for AbsoluteTemplateNameResult {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        check_arg_count("?absolute_template_name", &args, 1, 1)?;
        let base = string_arg("?absolute_template_name", &args, 0)?;
        Ok(Some(SimpleScalar::model(self.resolve_path(Some(&base)))))
    }
}

/// `NumberFormatter.get(key)` / `exec`: a number formatted with a format string in the environment's locale
/// (`getTemplateNumberFormat(key, stringBI, true)`, a `_TemplateModelException` blaming the `?string`).
fn format_number_string(
    n: &Number,
    format: &str,
    locale: &java_compat::text::Locale,
    c: crate::engine::numfmt::CFormat,
    ici: u32,
    blame: &crate::engine::error::Blame,
    target: &crate::engine::error::Blame,
) -> ModelResult<String> {
    let f = crate::engine::numfmt::number_format(format, locale, c, ici).map_err(|m| {
        let d = Desc::parts(vec![
            "Failed to get number format object for the ".into(),
            jquote(format),
            " number format string: ".into(),
            m.into(),
        ])
        .blame_detached(blame);
        ModelError::core(d.render(None, false))
    })?;
    // `ensureIsTemplateModelException("Failed to format number", e)` around formatNumberToPlainText's exception.
    f.format(n)
        .map_err(|_| ModelError::core(Desc::new("Failed to format number").blame_detached(target).render(None, false)))
}

/// `?c` of a number under `LegacyCFormat` (`LegacyCTemplateNumberFormat.format`): `Integer` and `Long` as
/// `toString()`, others with the prototype of the configuration's incompatible_improvements (`ici_2_3_21`: 2.3.21 or
/// later, `LEGACY_NUMBER_FORMAT_PROTOTYPE_2_3_21`).
pub fn format_c(n: &Number, ici_2_3_21: bool) -> String {
    match n {
        Number::Int(_) | Number::Long(_) => n.to_java_string(),
        _ if ici_2_3_21 => SimpleDecimalFormat::LEGACY_C_2_3_21.format(n),
        _ => SimpleDecimalFormat::LEGACY_C_2_3_0.format(n),
    }
}

/// Built-in methods that need the environment's formats, captured by value.
#[derive(Clone)]
struct Fmt {
    number: String,
    /// The `c_format` setting, and the environment's cached default number format's (see
    /// [`crate::engine::numfmt::default_c_format`]).
    c: crate::engine::numfmt::CFormat,
    default_c: Rc<std::cell::Cell<Option<crate::engine::numfmt::CFormat>>>,
    /// The configuration's incompatible_improvements.
    ici: u32,
    locale: java_compat::text::Locale,
    boolean: String,
    dates: crate::engine::dates::Dates,
}

impl Fmt {
    /// `EvalUtil.coerceModelToStringOrUnsupportedMarkup` for `?join` items.
    fn item_to_string(&self, m: &Model) -> ModelResult<String> {
        if let Some(n) = m.as_number() {
            // `getTemplateNumberFormat(null, true)`: nothing to blame.
            let f = crate::engine::numfmt::number_format(
                &self.number,
                &self.locale,
                crate::engine::numfmt::default_c_format(&self.number, &self.default_c, self.c),
                self.ici,
            )
            .map_err(|m| {
                let d = Desc::parts(vec![
                    "Failed to get number format object for the current number format string, ".into(),
                    jquote(&self.number),
                    ": ".into(),
                    m.into(),
                ]);
                ModelError::core(d.render(None, false))
            })?;
            return f.format(&n.get_as_number()?).map_err(ModelError::new);
        }
        if let Some(d) = m.as_date() {
            return crate::engine::dates::format_with_settings(&self.dates, d);
        }
        if let Some(mo) = m.as_markup() {
            return Ok(mo.markup());
        }
        if let Some(s) = m.as_scalar() {
            return Ok(s.get_as_string()?.unwrap_or_default());
        }
        if let Some(b) = m.as_boolean() {
            let b = b.get_as_boolean()?;
            if self.boolean == "true,false" {
                return Err(ModelError::new(
                    "Can't convert boolean to string automatically, because the \"boolean_format\" setting was \
                     \"true,false\", which is the legacy deprecated default, and we treat it as if no format was set.",
                ));
            }
            let (t, f) = self.boolean.split_once(',').unwrap_or(("true", "false"));
            return Ok(if b { t } else { f }.to_string());
        }
        Err(ModelError::new(format!(
            "Expected {}, but the expression has evaluated to {}.",
            a_or_an("string or something automatically convertible to string (number, date or boolean)"),
            a_or_an(&ftl_type_description(Some(m.as_ref())))
        )))
    }
}

/// `EvalUtil.compare(..., typeMismatchMeansNotEqual = true)` equality for `?seq_contains`/`?seq_index_of`.
fn lenient_equals(a: &Model, b: &Model) -> ModelResult<bool> {
    if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
        return Ok(
            x.get_as_number()?.compare(&y.get_as_number()?).map_err(ModelError::new)? == std::cmp::Ordering::Equal
        );
    }
    if let (Some(x), Some(y)) = (a.as_scalar(), b.as_scalar()) {
        let x = x.get_as_string()?.unwrap_or_default();
        let y = y.get_as_string()?.unwrap_or_default();
        return Ok(collator_compare(&x, &y) == std::cmp::Ordering::Equal);
    }
    if let (Some(x), Some(y)) = (a.as_boolean(), b.as_boolean()) {
        return Ok(x.get_as_boolean()? == y.get_as_boolean()?);
    }
    if let (Some(x), Some(y)) = (a.as_date(), b.as_date()) {
        // The date type checks throw even where a type mismatch means "not equal".
        let (tx, ty) = (x.date_type(), y.date_type());
        if tx == DateType::Unknown || ty == DateType::Unknown {
            let side = if tx == DateType::Unknown { "left" } else { "right" };
            return Err(ModelError::new(format!(
                "The {side} value of the comparison is a date-like value where it's not known if it's a date (no time \
                 part), time, or date-time, and thus can't be used in a comparison."
            )));
        }
        if tx != ty {
            return Err(ModelError::new(format!(
                "Can't compare dates of different types. Left date type is {}, right date type is {}.",
                crate::engine::dates::date_type_name(tx),
                crate::engine::dates::date_type_name(ty)
            )));
        }
        return Ok(x.get_as_millis()? == y.get_as_millis()?);
    }
    Ok(false)
}

/// `BuiltInsForSequences.modelsEqual`: `lenient_equals` with the comparison's error wrapped (its message, with its FTL
/// stack trace, follows).
fn models_equal(index: usize, item: &Model, searched: &Model) -> ModelResult<bool> {
    lenient_equals(item, searched).map_err(|e| {
        ModelError::core(format!(
            "This error has occurred when comparing sequence item at 0-based index {index} to the searched \
             item:\n{}{}",
            e.message,
            crate::engine::error::NESTED_STACK_TRACE
        ))
    })
}

/// `?seq_contains`, `?seq_index_of` or `?seq_last_index_of` called directly on a lambda built-in's result
/// (`BuiltInWithDirectCallOptimization.setDirectlyCalled` enables the lazily generated result): the method searches
/// it as `BIMethodForCollection.exec` and `seq_index_ofBI.BIMethod.findInCol` iterate a collection, so elements are
/// generated only as far as the search goes. `None`: not such a call.
pub(crate) fn direct_call_lazy_search(env: &mut Environment, bi: &BuiltIn, args: &[Expr]) -> R<Option<Option<Model>>> {
    let name = snake(&bi.key);
    let find_first = match name.as_str() {
        "seq_contains" | "seq_index_of" => true,
        "seq_last_index_of" => false,
        _ => return Ok(None),
    };
    if crate::engine::streams::stream_builtin(&bi.target).is_none() {
        return Ok(None);
    }
    let crate::engine::streams::Listable::Lazy(mut l) = env.eval_listable(&bi.target)? else { unreachable!() };
    let mut a: Args = Vec::with_capacity(args.len());
    for x in args {
        a.push(env.eval(x)?);
    }
    let key = format!("?{}", bi.key);
    let contains = name == "seq_contains";
    if contains { arg_count(&key, &a, 1, 1) } else { arg_count(&key, &a, 1, 2) }.map_err(|e| env.model_error(e))?;
    // `findInCol(searched, allowedRangeStart, allowedRangeEnd)`.
    let (range_start, range_end) = if a.len() > 1 {
        let start = number_arg(&key, &a, 1).map_err(|e| env.model_error(e))?.to_i32();
        if find_first { (start, i32::MAX) } else { (0, start) }
    } else {
        (0, i32::MAX)
    };
    let searched = a[0].clone();
    let mut found: i32 = -1;
    if range_end >= 0 {
        let mut idx: i32 = 0;
        while env.lazy_has_next(&mut l)? {
            if idx > range_end {
                break;
            }
            let current = env.lazy_next(&mut l)?.flatten();
            if idx >= range_start
                && let (Some(current), Some(searched)) = (&current, &searched)
                && models_equal(idx as usize, current, searched).map_err(|e| env.model_error(e))?
            {
                found = idx;
                if find_first {
                    break;
                }
            }
            idx += 1;
        }
    }
    Ok(Some(Some(if contains { BooleanValue::model(found != -1) } else { SimpleNumber::model(found) })))
}

/// Evaluates `target?key`.
pub fn eval_builtin(env: &mut Environment, e: &Expr, bi: &BuiltIn) -> R<Option<Model>> {
    let name = snake(&bi.key);
    let fmt = Fmt {
        number: env.number_format.clone(),
        c: env.c_format,
        default_c: env.default_c.clone(),
        ici: env.cfg.incompatible_improvements,
        locale: env.locale.clone(),
        boolean: env.boolean_format.clone(),
        dates: env.dates.clone(),
    };
    let _ = e;
    match name.as_str() {
        // ---- Existence ----
        "has_content" => {
            let v = env.eval_tolerant(&bi.target)?;
            let empty = is_empty(v.as_ref()).map_err(|er| env.model_error(er))?;
            bool_result(!empty)
        }
        "exists" => {
            let v = env.eval_tolerant(&bi.target)?;
            bool_result(v.is_some())
        }
        "if_exists" => {
            let v = env.eval_tolerant(&bi.target)?;
            Ok(Some(v.unwrap_or_else(|| Rc::new(crate::engine::eval::EmptyDefault))))
        }
        "default" => {
            let v = env.eval_tolerant(&bi.target)?;
            match v {
                Some(v) => Ok(Some(method(
                    "freemarker.core.BuiltInsForExistenceHandling$defaultBI$ConstantMethod",
                    move |_| Ok(Some(v.clone())),
                ))),
                None => Ok(Some(method("freemarker.core.BuiltInsForExistenceHandling$defaultBI$1", |args| {
                    for a in args {
                        if a.is_some() {
                            return Ok(a);
                        }
                    }
                    Ok(None)
                }))),
            }
        }
        // ---- Multiple types ----
        "c" | "cn" => {
            let v = env.eval(&bi.target)?;
            let Some(m) = &v else {
                if name == "cn" {
                    return string_result(env.c_format.null_string());
                }
                return Err(env.invalid_reference(&bi.target));
            };
            if let Some(n) = m.as_number() {
                let n = n.get_as_number().map_err(|er| env.model_error(er))?;
                return string_result(env.c_format.format_number(&n));
            }
            if let Some(b) = m.as_boolean() {
                let b = b.get_as_boolean().map_err(|er| env.model_error(er))?;
                return string_result(if b { "true" } else { "false" });
            }
            if let Some(s) = m.as_scalar() {
                let s = s.get_as_string().map_err(|er| env.model_error(er))?.unwrap_or_default();
                return string_result(env.c_format.format_string(&s));
            }
            Err(env.unexpected_type(
                "freemarker.core.UnexpectedTypeException",
                &bi.target,
                v.as_ref(),
                "number, boolean, or string",
                vec![],
            ))
        }
        "string" => {
            let v = env.eval(&bi.target)?;
            let Some(m) = &v else { return Err(env.invalid_reference(&bi.target)) };
            if let Some(n) = m.as_number() {
                let n = n.get_as_number().map_err(|er| env.model_error(er))?;
                // NumberFormatter's constructor: `getTemplateNumberFormat(stringBI.this, true)`; the number is formatted
                // when the string is asked for.
                let format = crate::engine::numfmt::number_format(
                    &env.number_format,
                    &env.locale,
                    env.default_c_format(),
                    env.cfg.incompatible_improvements,
                );
                if format.is_err() {
                    env.format_number_as(&n, Some(e), "freemarker.core._TemplateModelException")?;
                }
                let blame = crate::engine::error::Blame::of(e, env.expr_location(e));
                let target = crate::engine::error::Blame::of(&bi.target, env.expr_location(&bi.target));
                let plain = format.unwrap().format(&n).map_err(|_| {
                    ModelError::core(Desc::new("Failed to format number").blame_detached(&target).render(None, false))
                });
                return Ok(Some(Rc::new(StringBiResult {
                    plain,
                    kind: StringBiKind::Number(
                        n,
                        env.locale.clone(),
                        env.c_format,
                        env.cfg.incompatible_improvements,
                        blame,
                        target,
                    ),
                })));
            }
            if m.as_date().is_some() {
                return crate::engine::dates::string_bi_of_date(env, e, bi, m);
            }
            if let Some(b) = m.as_boolean() {
                let b = b.get_as_boolean().map_err(|er| env.model_error(er))?;
                // BooleanFormatter.getAsString: a boolean that is also a string gives that string ("Boolean should
                // have come first... but that change would be non-BC"), else formatBoolean(b, true).
                let plain = match m.as_scalar() {
                    Some(sc) => sc.get_as_string().map(Option::unwrap_or_default),
                    None => Ok(env
                        .true_and_false_strings()
                        .map_or_else(|| if b { "true" } else { "false" }.to_string(), |(t, f)| if b { t } else { f })),
                };
                return Ok(Some(Rc::new(StringBiResult { plain, kind: StringBiKind::Boolean(b) })));
            }
            if let Some(s) = m.as_scalar() {
                let s = s.get_as_string().map_err(|er| env.model_error(er))?.unwrap_or_default();
                return string_result(s);
            }
            if m.as_markup().is_some() {
                return Ok(Some(m.clone()));
            }
            if env.classic != 0 {
                if let Some(s) = m.bean_classic_string() {
                    return string_result(s);
                }
            }
            Err(env.unexpected_type(
                "freemarker.core.UnexpectedTypeException",
                &bi.target,
                v.as_ref(),
                "number, date, boolean or string",
                vec![],
            ))
        }
        "size" if crate::engine::streams::stream_builtin(&bi.target).is_some() => {
            let crate::engine::streams::Listable::Lazy(mut l) = env.eval_listable(&bi.target)? else { unreachable!() };
            let limit = env.size_counting_limit(e);
            let size = match l.known_size {
                Some(n) if limit == Some(1) => n.min(1),
                Some(n) => n,
                None => {
                    // `while (iterator.hasNext()) { counter++; if (counter == countingLimit) break; next(); }`.
                    let mut counter = 0;
                    while env.lazy_has_next(&mut l)? {
                        counter += 1;
                        if Some(counter) == limit {
                            break;
                        }
                        env.lazy_next(&mut l)?;
                    }
                    counter
                }
            };
            Ok(Some(SimpleNumber::model(size as i32)))
        }
        "size" => {
            let v = env.eval(&bi.target)?;
            let Some(m) = &v else { return Err(env.invalid_reference(&bi.target)) };
            let size = if let Some(s) = m.as_sequence() {
                s.size().map_err(|er| env.model_error(er))?
            } else if let Some(Ok(n)) = m.as_collection().and_then(|c| c.size()) {
                n
            } else if let Some(n) = m.as_hash().and_then(|h| h.size()) {
                n.map_err(|er| env.model_error(er))?
            } else {
                return Err(env.unexpected_type(
                    "freemarker.core.UnexpectedTypeException",
                    &bi.target,
                    v.as_ref(),
                    "extended-hash or sequence or extended collection",
                    vec![],
                ));
            };
            Ok(Some(SimpleNumber::model(size as i32)))
        }
        "is_string" => type_check(env, bi, |m| m.as_scalar().is_some()),
        "is_number" => type_check(env, bi, |m| m.as_number().is_some()),
        "is_boolean" => type_check(env, bi, |m| m.as_boolean().is_some()),
        "is_date" | "is_date_like" => type_check(env, bi, |m| m.as_date().is_some()),
        "is_hash" => type_check(env, bi, |m| m.as_hash().is_some()),
        "is_hash_ex" => type_check(env, bi, |m| m.as_hash().is_some_and(|h| h.keys().is_some())),
        "is_sequence" => type_check(env, bi, |m| m.as_sequence().is_some()),
        "is_collection" => type_check(env, bi, |m| m.as_collection().is_some()),
        "is_collection_ex" => type_check(env, bi, |m| m.as_collection().is_some_and(|c| c.size().is_some())),
        "is_enumerable" => type_check(env, bi, |m| m.as_sequence().is_some() || m.as_collection().is_some()),
        "is_indexable" => type_check(env, bi, |m| m.as_sequence().is_some()),
        "is_method" => type_check(env, bi, |m| m.as_method().is_some()),
        "is_macro" => type_check(env, bi, |m| macro_of(m).is_some_and(|x| !x.is_function())),
        "is_directive" => {
            type_check(env, bi, |m| m.as_directive().is_some() || m.as_transform().is_some() || macro_of(m).is_some())
        }
        "is_transform" => type_check(env, bi, |m| m.as_transform().is_some()),
        "is_node" => type_check(env, bi, |m| m.as_node().is_some()),
        "is_markup_output" => type_check(env, bi, |m| m.as_markup().is_some()),
        "namespace" => {
            let v = env.eval(&bi.target)?;
            match v.as_ref().and_then(macro_of) {
                Some(m) => Ok(env.macro_namespace(&m).map(|n| n as Model)),
                None => Err(env.unexpected_type(
                    "freemarker.core.UnexpectedTypeException",
                    &bi.target,
                    v.as_ref(),
                    "macro or function",
                    vec![],
                )),
            }
        }
        // ---- Lazy conditionals ----
        "then" => {
            let args = bi.args.as_ref().unwrap();
            let b = env.eval_to_boolean(&bi.target)?;
            let x = if b { &args[0] } else { &args[1] };
            env.eval(x)
        }
        "switch" => {
            let args = bi.args.as_ref().unwrap();
            let non_missing = |env: &mut Environment, x: &Expr| -> R<Model> {
                match env.eval(x)? {
                    Some(v) => Ok(v),
                    None => Err(env.invalid_reference(x)),
                }
            };
            let tv = non_missing(env, &bi.target)?;
            let mut i = 0;
            while i + 1 < args.len() {
                let cv = non_missing(env, &args[i])?;
                if env.compare(
                    Some(&tv),
                    Some(&bi.target),
                    CmpOp::Eq,
                    Some("=="),
                    Some(&cv),
                    Some(&args[i]),
                    e,
                    true,
                    false,
                )? {
                    return non_missing(env, &args[i + 1]).map(Some);
                }
                i += 2;
            }
            if args.len() % 2 == 1 {
                return non_missing(env, &args[args.len() - 1]).map(Some);
            }
            Err(env.misc_error(Desc::new(
                "The value before ?switch(case1, value1, case2, value2, ...) didn't match any of the case parameters, and there was no default value parameter (an additional last parameter) eithter. ",
            ).blame(&bi.target, env.expr_location(&bi.target))))
        }
        // ---- Output formats ----
        "no_esc" | "esc" => {
            let BuiltInBinding::MarkupOutputFormat(of) = &bi.binding else {
                return Err(env.misc_error(Desc::new(format!("?{} needs a markup output format.", bi.key))));
            };
            let v = env.eval(&bi.target)?;
            match env.coerce_to_string_or_markup(v.as_ref(), &bi.target, "")? {
                StringOrMarkup::Str(s) => Ok(Some(Rc::new(if name == "no_esc" {
                    MarkupOutput::from_markup(of.clone(), s)
                } else {
                    MarkupOutput::from_plain(of.clone(), s)
                }))),
                StringOrMarkup::Markup(mo) => {
                    if &mo.format == of {
                        Ok(Some(Rc::new(mo)))
                    } else {
                        match &mo.plain {
                            Some(p) => Ok(Some(Rc::new(MarkupOutput::from_plain(of.clone(), p.clone())))),
                            None => Err(env.misc_error(Desc::new(format!(
                                "The left side operand of ?{} is in {} format, which differs from the current output format, {}. Conversion wasn't possible.",
                                bi.key, mo.format, of
                            )).blame(&bi.target, env.expr_location(&bi.target)))),
                        }
                    }
                }
            }
        }
        "markup_string" => {
            let v = env.eval(&bi.target)?;
            match v.as_ref().and_then(|m| m.as_markup()) {
                Some(mo) => string_result(mo.markup()),
                None => Err(env.unexpected_type(
                    "freemarker.core.NonMarkupOutputException",
                    &bi.target,
                    v.as_ref(),
                    "markup output",
                    vec![],
                )),
            }
        }
        // ---- Loop variables ----
        "index" | "counter" | "has_next" | "is_first" | "is_last" | "item_parity" | "item_parity_cap"
        | "is_odd_item" | "is_even_item" | "item_cycle" => loop_var_builtin(env, bi, &name),
        // ---- Hashes ----
        "keys" | "values" => {
            let v = env.eval(&bi.target)?;
            match v.as_ref().and_then(|m| m.as_hash()).filter(|h| h.keys().is_some()) {
                Some(h) => {
                    let items = if name == "keys" {
                        h.nullable_keys().unwrap().map_err(|er| env.model_error(er))?
                    } else {
                        h.values().unwrap().map_err(|er| env.model_error(er))?
                    };
                    Ok(Some(CollSeq::model(items)))
                }
                None => Err(env.unexpected_type(
                    "freemarker.core.NonExtendedHashException",
                    &bi.target,
                    v.as_ref(),
                    "extended hash",
                    vec![],
                )),
            }
        }
        // ---- Sequences ----
        "first" if crate::engine::streams::stream_builtin(&bi.target).is_some() => {
            let crate::engine::streams::Listable::Lazy(mut l) = env.eval_listable(&bi.target)? else { unreachable!() };
            if env.lazy_has_next(&mut l)? { Ok(env.lazy_next(&mut l)?.flatten()) } else { Ok(None) }
        }
        "first" | "last" => {
            let items = target_sequence_or_collection(env, bi)?;
            Ok(if name == "first" { items.first().cloned().flatten() } else { items.last().cloned().flatten() })
        }
        "reverse" => {
            let m = target_sequence(env, bi)?;
            let mut items = seq_items(env, &m)?;
            items.reverse();
            Ok(Some(SimpleSequence::with_class(
                items,
                "freemarker.core.BuiltInsForSequences$reverseBI$ReverseSequence",
            )))
        }
        "join" => {
            let items = target_listable_items_of(env, bi, true)?;
            let key = bi.key.clone();
            Ok(Some(method("freemarker.core.BuiltInsForSequences$joinBI$BIMethodForCollection", move |args| {
                arg_count(&format!("?{key}"), &args, 1, 3)?;
                let sep = string_arg(&format!("?{key}"), &args, 0)?;
                let empty = opt_string_arg(&format!("?{key}"), &args, 1)?;
                let after = opt_string_arg(&format!("?{key}"), &args, 2)?;
                let mut sb = String::new();
                let mut had = false;
                for (idx, it) in items.iter().enumerate() {
                    if let Some(m) = it {
                        if had {
                            sb.push_str(&sep);
                        } else {
                            had = true;
                        }
                        match fmt.item_to_string(m) {
                            Ok(s) => sb.push_str(&s),
                            Err(er) => {
                                return Err(ModelError::core(format!(
                                    "\"?{key}\" failed at index {idx} with this error:\n\n---begin-message---\n{}\n---end-message---",
                                    er.message
                                )));
                            }
                        }
                    }
                }
                if had {
                    if let Some(a) = after {
                        sb.push_str(&a);
                    }
                } else if let Some(e) = empty {
                    sb.push_str(&e);
                }
                Ok(Some(SimpleScalar::model(sb)))
            })))
        }
        "seq_contains" | "seq_index_of" | "seq_last_index_of" => {
            let items = target_listable_items(env, bi)?;
            let key = format!("?{}", bi.key);
            let kind = name.clone();
            Ok(Some(method("freemarker.core.BuiltInsForSequences$seq_containsBI$BIMethodForCollection", move |args| {
                if kind == "seq_contains" {
                    arg_count(&key, &args, 1, 1)?;
                } else {
                    arg_count(&key, &args, 1, 2)?;
                }
                // A null item or searched value compares as not equal (`leftNullReturnsFalse`, `rightNullReturnsFalse`).
                let target = args[0].clone();
                if kind == "seq_contains" {
                    if let Some(target) = &target {
                        for (i, it) in items.iter().enumerate() {
                            if let Some(it) = it {
                                if models_equal(i, it, target)? {
                                    return Ok(Some(BooleanValue::model(true)));
                                }
                            }
                        }
                    }
                    return Ok(Some(BooleanValue::model(false)));
                }
                let Some(target) = target else {
                    if args.len() > 1 {
                        number_arg(&key, &args, 1)?;
                    }
                    return Ok(Some(SimpleNumber::model(-1)));
                };
                let n = items.len() as i64;
                let start = if args.len() > 1 {
                    number_arg(&key, &args, 1)?.to_i64()
                } else if kind == "seq_index_of" {
                    0
                } else {
                    n - 1
                };
                if kind == "seq_index_of" {
                    let mut i = start.max(0);
                    while i < n {
                        if let Some(it) = &items[i as usize] {
                            if models_equal(i as usize, it, &target)? {
                                return Ok(Some(SimpleNumber::model(i as i32)));
                            }
                        }
                        i += 1;
                    }
                } else {
                    let mut i = start.min(n - 1);
                    while i >= 0 {
                        if let Some(it) = &items[i as usize] {
                            if models_equal(i as usize, it, &target)? {
                                return Ok(Some(SimpleNumber::model(i as i32)));
                            }
                        }
                        i -= 1;
                    }
                }
                Ok(Some(SimpleNumber::model(-1)))
            })))
        }
        "sort" => {
            let m = target_sequence(env, bi)?;
            sort(env, &m, None).map(Some)
        }
        "sort_by" => {
            let m = target_sequence(env, bi)?;
            let key = bi.key.clone();
            let fm: Model = method("freemarker.core.BuiltInsForSequences$sort_byBI$BIMethod", move |args| {
                arg_count(&format!("?{key}"), &args, 1, 1)?;
                let a = args[0].clone();
                let keys: Vec<String> = match &a {
                    Some(x) if x.as_scalar().is_some() => {
                        vec![x.as_scalar().unwrap().get_as_string()?.unwrap_or_default()]
                    }
                    Some(x) if x.as_sequence().is_some() => {
                        let s = x.as_sequence().unwrap();
                        let mut v = Vec::new();
                        for i in 0..s.size()? {
                            match s.get(i)?.as_ref().and_then(|y| y.as_scalar()) {
                                Some(y) => v.push(y.get_as_string()?.unwrap_or_default()),
                                None => {
                                    return Err(ModelError::core(format!(
                                        "The argument to ?{key}(key), when it's a sequence, must be a sequence of strings, but the item at index {i} is not a string."
                                    )));
                                }
                            }
                        }
                        v
                    }
                    _ => {
                        return Err(ModelError::core(format!(
                            "The argument to ?{key}(key) must be a string (the name of the subvariable), or a sequence of strings (the \"path\" to the subvariable)."
                        )));
                    }
                };
                sort_items(&m, Some(&keys))
            });
            Ok(Some(fm))
        }
        "chunk" => {
            let m = target_sequence(env, bi)?;
            let items = seq_items(env, &m)?;
            let key = format!("?{}", bi.key);
            Ok(Some(method("freemarker.core.BuiltInsForSequences$chunkBI$BIMethod", move |args| {
                arg_count(&key, &args, 1, 2)?;
                let size = number_arg(&key, &args, 0)?.to_i32();
                if size < 1 {
                    return Err(ModelError::core(format!(
                        "{key}(...) argument #1 had invalid value: The value must be at least 1"
                    )));
                }
                let fill = args.get(1).cloned().flatten();
                let size = size as usize;
                let mut chunks = Vec::new();
                for c in items.chunks(size) {
                    let mut v: Vec<Option<Model>> = c.to_vec();
                    if let Some(f) = &fill {
                        while v.len() < size {
                            v.push(Some(f.clone()));
                        }
                    }
                    chunks.push(Some(SimpleSequence::model(v)));
                }
                Ok(Some(SimpleSequence::with_class(
                    chunks,
                    "freemarker.core.BuiltInsForSequences$chunkBI$ChunkedSequence",
                )))
            })))
        }
        "filter" | "map" | "take_while" | "drop_while" if bi.args.is_some() => env.eval_stream_eagerly(e, bi),
        "with_args" | "with_args_last" => with_args_builtin(env, bi, name == "with_args_last"),
        "min" | "max" => {
            let items = target_listable_items_of(env, bi, true)?;
            let op = if name == "min" { CmpOp::Lt } else { CmpOp::Gt };
            let mut best: Option<Model> = None;
            for cur in items.into_iter().flatten() {
                let better = match &best {
                    None => true,
                    Some(b) => env.compare(Some(&cur), None, op, None, Some(b), None, e, true, false)?,
                };
                if better {
                    best = Some(cur);
                }
            }
            Ok(best)
        }
        "sequence" => {
            // A sequence is returned as it is (so an endless range works too).
            if crate::engine::streams::stream_builtin(&bi.target).is_none() {
                let v = env.eval(&bi.target)?;
                if v.as_ref().is_some_and(|m| m.as_sequence().is_some()) {
                    return Ok(v);
                }
                let items = sequence_or_collection_items(env, bi, v)?;
                return Ok(Some(SimpleSequence::model(items)));
            }
            let items = target_listable_items(env, bi)?;
            Ok(Some(SimpleSequence::model(items)))
        }
        // ---- Strings ----
        "length" => {
            let s = target_string(env, bi)?;
            Ok(Some(SimpleNumber::model(utf16_len(&s) as i32)))
        }
        // `s.toUpperCase(env.getLocale())`; the `c_` forms use `Locale.ROOT`.
        "upper_case" => string_result(upper_in(&target_string(env, bi)?, &env.locale)),
        "lower_case" => string_result(lower_in(&target_string(env, bi)?, &env.locale)),
        "c_upper_case" => string_result(upper(&target_string(env, bi)?)),
        "c_lower_case" => string_result(lower(&target_string(env, bi)?)),
        "cap_first" | "uncap_first" => {
            let s = target_string(env, bi)?;
            // Skips leading white-space, then changes the case of the first character.
            let mut out = String::new();
            let mut done = false;
            for c in s.chars() {
                if !done && !c.is_whitespace() {
                    if name == "cap_first" {
                        out.extend(c.to_uppercase());
                    } else {
                        out.extend(c.to_lowercase());
                    }
                    done = true;
                } else {
                    out.push(c);
                }
            }
            string_result(out)
        }
        "capitalize" => string_result(capitalize(&target_string(env, bi)?)),
        "trim" => string_result(java_trim(&target_string(env, bi)?)),
        "chop_linebreak" => {
            let s = target_string(env, bi)?;
            let r =
                s.strip_suffix("\r\n").or_else(|| s.strip_suffix('\n')).or_else(|| s.strip_suffix('\r')).unwrap_or(&s);
            string_result(r)
        }
        "html" | "web_safe" | "xml" | "xhtml" | "rtf" => {
            // `BuiltInForLegacyEscaping`: a markup output value whose format escapes the same way is returned as is.
            let v = env.eval(&bi.target)?;
            if let Some(m) = &v {
                if m.as_markup().is_some_and(|mo| mo.format.is_legacy_builtin_bypassed(&name)) {
                    return Ok(Some(m.clone()));
                }
            }
            let s = env.coerce_to_plain_text(v.as_ref(), &bi.target)?;
            string_result(match name.as_str() {
                // `htmlBI` (`XHTMLEnc`) from incompatible_improvements 2.3.20, its `BIBeforeICI2d3d20` before.
                "html" | "web_safe" if bi.class == "BuiltInsForStringsEncoding$htmlBI" => {
                    escape(&OutputFormat::Html, &s)
                }
                "html" | "web_safe" => crate::string_util::html_enc(&s),
                "xml" => escape(&OutputFormat::Xml, &s),
                "xhtml" => escape(&OutputFormat::Xhtml, &s),
                _ => escape(&OutputFormat::Rtf, &s),
            })
        }
        "j_string" => string_result(java_string_enc(&target_string(env, bi)?)),
        "js_string" => string_result(js_string_enc(&target_string(env, bi)?, false)),
        "json_string" => string_result(js_string_enc(&target_string(env, bi)?, true)),
        "word_list" => {
            let s = target_string(env, bi)?;
            let words: Vec<Option<Model>> = s
                .split(|c: char| c.is_whitespace())
                .filter(|w| !w.is_empty())
                .map(|w| Some(SimpleScalar::model(w)))
                .collect();
            Ok(Some(SimpleSequence::model(words)))
        }
        "boolean" => {
            let s = target_string(env, bi)?;
            match s.as_str() {
                "true" => bool_result(true),
                "false" => bool_result(false),
                _ if env.true_and_false_strings().is_some_and(|(t, _)| t == s) => bool_result(true),
                _ if env.true_and_false_strings().is_some_and(|(_, f)| f == s) => bool_result(false),
                _ => Err(env.misc_error(
                    Desc::parts(vec!["Can't convert this string to boolean: ".into(), jquote(&s)])
                        .blame(e, env.expr_location(e)),
                )),
            }
        }
        "number" => {
            let v = env.eval(&bi.target)?;
            if let Some(m) = &v {
                if m.as_number().is_some() {
                    return Ok(Some(m.clone()));
                }
            }
            let s = env.coerce_to_plain_text(v.as_ref(), &bi.target)?;
            let t = java_trim(&s);
            match number::engine::to_number(t) {
                Some(n) => Ok(Some(SimpleNumber::model(n))),
                None => Err(env.misc_error(
                    Desc::parts(vec!["Can't convert this string to number: ".into(), jquote(&s)])
                        .blame(&bi.target, env.expr_location(&bi.target)),
                )),
            }
        }
        "starts_with" | "ends_with" | "contains" | "index_of" | "last_index_of" | "ensure_starts_with"
        | "ensure_ends_with" | "remove_beginning" | "remove_ending" | "keep_before" | "keep_after"
        | "keep_before_last" | "keep_after_last" | "split" | "replace" | "substring" | "left_pad" | "right_pad" => {
            let s = target_string(env, bi)?;
            string_method(&name, format!("?{}", bi.key), s).map(Some)
        }
        "truncate" | "truncate_w" | "truncate_c" | "truncate_m" | "truncate_w_m" | "truncate_c_m" => {
            let s = target_string(env, bi)?;
            Ok(Some(truncate_method(&name, format!("?{}", bi.key), s, env.cfg.truncate_builtin_algorithm.clone())))
        }
        "matches" => {
            let s = target_string(env, bi)?;
            let m = format!("?{}", bi.key);
            Ok(Some(strings_method("freemarker.core.BuiltInsForStringsRegexp$matchesBI$MatcherBuilder", move |args| {
                arg_count(&m, &args, 1, 2)?;
                let p = string_arg(&m, &args, 0)?;
                let flags = if args.len() > 1 { parse_flags(&string_arg(&m, &args, 1)?) } else { 0 };
                let pattern = get_pattern(&p, flags)?;
                Ok(Some(Rc::new(RegexMatch {
                    pattern,
                    input: s.clone(),
                    entire: Default::default(),
                    parts: Default::default(),
                })))
            })))
        }
        "groups" => {
            let v = env.eval(&bi.target)?;
            // `assertNonNull(targetModel, env)` blames the built-in call itself.
            let Some(m) = &v else { return Err(env.invalid_reference(e)) };
            let any = m.as_any();
            if let Some(r) = any.and_then(|a| a.downcast_ref::<RegexMatch>()) {
                return r.groups().map(Some).map_err(|e| env.model_error(e));
            }
            if let Some(g) = any.and_then(|a| a.downcast_ref::<MatchWithGroups>()) {
                return Ok(Some(g.groups.clone()));
            }
            Err(env.unexpected_type(
                "freemarker.core.UnexpectedTypeException",
                &bi.target,
                v.as_ref(),
                "regular expression matcher",
                vec![],
            ))
        }
        // ---- Numbers ----
        "round" | "floor" | "ceiling" => {
            // `new BigDecimal(num.doubleValue())`, plus 1/2 for ?round, then `divide(ONE, 0, FLOOR/CEILING)`.
            let n = target_number(env, bi)?;
            let d = n.to_f64();
            let b = if d.is_finite() {
                number::exact_decimal(d)
            } else {
                n.to_big_decimal().unwrap_or(number::BigDecimal::from_i64(0))
            };
            let (b, mode) = match name.as_str() {
                "round" => (b.add(&number::BigDecimal::parse("0.5").unwrap()), number::Rounding::Floor),
                "floor" => (b, number::Rounding::Floor),
                _ => (b, number::Rounding::Ceiling),
            };
            let r = b.set_scale(0, mode);
            Ok(Some(SimpleNumber::model(simplify_integer(r))))
        }
        "int" => Ok(Some(SimpleNumber::model(Number::Int(target_number(env, bi)?.to_i32())))),
        "long" => {
            // `longBI`: a date (that is not also a number) gives its milliseconds.
            let v = env.eval(&bi.target)?;
            if let Some(m) = &v {
                if m.as_number().is_none() {
                    if let Some(d) = m.as_date() {
                        let millis = d.get_as_millis().map_err(|er| env.model_error(er))?;
                        return Ok(Some(SimpleNumber::model(Number::Long(millis))));
                    }
                }
            }
            let n = env.model_to_number(v.as_ref(), &bi.target)?;
            Ok(Some(SimpleNumber::model(Number::Long(n.to_i64()))))
        }
        "short" => Ok(Some(SimpleNumber::model(Number::Short(target_number(env, bi)?.to_i64() as i16)))),
        "byte" => Ok(Some(SimpleNumber::model(Number::Byte(target_number(env, bi)?.to_i64() as i8)))),
        "double" => Ok(Some(SimpleNumber::model(Number::Double(target_number(env, bi)?.to_f64())))),
        "float" => Ok(Some(SimpleNumber::model(Number::Float(target_number(env, bi)?.to_f64() as f32)))),
        "abs" => {
            let n = target_number(env, bi)?;
            Ok(Some(SimpleNumber::model(if n.signum() < 0 { negate_abs(&n) } else { n })))
        }
        "is_infinite" => bool_result(target_number(env, bi)?.is_infinite()),
        "is_nan" => bool_result(target_number(env, bi)?.is_nan()),
        "lower_abc" | "upper_abc" => {
            // `abcBI`: `NumberUtil.toIntExact`, then at least 1 (sic "of to").
            let tme = "freemarker.core._TemplateModelException";
            let n = match to_int_exact(&target_number(env, bi)?) {
                Ok(n) => n,
                Err(why) => {
                    return Err(env.error(
                        tme,
                        Desc::parts(vec![
                            "The left side operand value isn't compatible with ?".into(),
                            bi.key.clone(),
                            ": ".into(),
                            why,
                        ])
                        .blame(&bi.target, env.expr_location(&bi.target)),
                    ));
                }
            };
            if n < 1 {
                return Err(env.error(
                    tme,
                    Desc::parts(vec![
                        "The left side operand of to ?".into(),
                        bi.key.clone(),
                        " must be at least 1, but was ".into(),
                        n.to_string(),
                        ".".into(),
                    ])
                    .blame(&bi.target, env.expr_location(&bi.target)),
                ));
            }
            let mut s = String::new();
            let mut n = n as u32;
            while n > 0 {
                n -= 1;
                let c = (b'a' + (n % 26) as u8) as char;
                s.insert(0, if name == "upper_abc" { c.to_ascii_uppercase() } else { c });
                n /= 26;
            }
            string_result(s)
        }
        "url" | "url_path" => {
            let s = target_string(env, bi)?;
            Ok(Some(crate::engine::url::UrlBiResult::model(&bi.key, s, name == "url_path", env.encodings.clone())))
        }
        "absolute_template_name" => {
            let path = target_string(env, bi)?;
            let base = Some(env.expr_template.name.clone()).filter(|n| !n.is_empty());
            Ok(Some(Rc::new(AbsoluteTemplateNameResult { path, base, classic: env.classic != 0 })))
        }
        // `apiBI`: `api_builtin_enabled` is not carried; it stays `false` (Keycloak's), so `?api` always fails.
        "api" => Err(env.misc_error(
            Desc::new(
                "Can't use ?api, because the \"api_builtin_enabled\" configuration setting is false. Think twice \
                 before you set it to true though. Especially, it shouldn't abused for modifying Map-s and \
                 Collection-s.",
            )
            .blame(e, env.expr_location(e)),
        )),
        "new" => crate::engine::dynamic::new_builtin(env, e, bi),
        "interpret" => crate::engine::dynamic::interpret_builtin(env, e, bi),
        "eval" => crate::engine::dynamic::eval_builtin(env, e, bi),
        "eval_json" => crate::engine::dynamic::eval_json_builtin(env, e, bi),
        _ => {
            if let Some(r) = crate::engine::dates::eval_date_builtin(env, e, bi, &name) {
                return r;
            }
            Err(env.misc_error(
                Desc::new(format!("The built-in ?{} is not supported by freemarker-rs yet.", bi.key))
                    .blame(e, env.expr_location(e)),
            ))
        }
    }
}

/// `NumberUtil.toIntExact`; the `ArithmeticException` message on a loss.
fn to_int_exact(n: &Number) -> Result<i32, String> {
    let lossy = || format!("Can't convert {} to type Integer without loss.", n.to_java_string());
    match n {
        Number::Int(v) => Ok(*v),
        Number::Short(v) => Ok(*v as i32),
        Number::Byte(v) => Ok(*v as i32),
        Number::Long(v) => i32::try_from(*v).map_err(|_| lossy()),
        Number::Float(_) | Number::Double(_) => {
            let d = n.to_f64();
            if d % 1.0 != 0.0 || d.is_nan() || d < i32::MIN as f64 || d > i32::MAX as f64 {
                Err(lossy())
            } else {
                Ok(d as i32)
            }
        }
        Number::BigInteger(v) => i32::try_from(v).map_err(|_| lossy()),
        Number::BigDecimal(b) => {
            let whole = b.set_scale(0, number::Rounding::Floor);
            let in_range = whole.cmp(&number::BigDecimal::from_i64(i32::MAX as i64)).is_le()
                && whole.cmp(&number::BigDecimal::from_i64(i32::MIN as i64)).is_ge();
            if whole.cmp(b).is_eq() && in_range { Ok(n.to_i32()) } else { Err(lossy()) }
        }
    }
}

fn negate_abs(n: &Number) -> Number {
    match n {
        Number::Int(v) => match v.checked_abs() {
            Some(x) => Number::Int(x),
            None => Number::Long((*v as i64).abs()),
        },
        Number::Long(v) => Number::Long(v.wrapping_abs()),
        Number::Short(v) => Number::Int((*v as i32).abs()),
        Number::Byte(v) => Number::Int((*v as i32).abs()),
        Number::Float(v) => Number::Float(v.abs()),
        Number::Double(v) => Number::Double(v.abs()),
        Number::BigInteger(v) => Number::BigInteger(num_traits::Signed::abs(v)),
        Number::BigDecimal(v) => Number::BigDecimal(v.negate()),
    }
}

/// `?round`/`?floor`/`?ceiling` results: `BigDecimal.setScale(0)` then `OptimizerUtil`-like narrowing is not done
/// at 2.3.0; the BigDecimal is kept.
fn simplify_integer(b: number::BigDecimal) -> Number {
    Number::BigDecimal(b)
}

fn type_check(env: &mut Environment, bi: &BuiltIn, f: impl Fn(&Model) -> bool) -> R<Option<Model>> {
    let v = env.eval(&bi.target)?;
    match &v {
        Some(m) => bool_result(f(m)),
        None => Err(env.invalid_reference(&bi.target)),
    }
}

fn loop_var_builtin(env: &mut Environment, bi: &BuiltIn, name: &str) -> R<Option<Model>> {
    let BuiltInBinding::LoopVariable(var) = &bi.binding else { unreachable!() };
    let ctx = env.locals.iter().rev().find_map(|l| match l {
        crate::engine::Local::Iter(c) => {
            let b = c.borrow();
            let visible = b.visible.as_deref() == Some(var.as_str())
                || (b.visible.is_some() && b.loop_var2.as_deref() == Some(var.as_str()));
            if visible { Some(c.clone()) } else { None }
        }
        _ => None,
    });
    let Some(ctx) = ctx else {
        return Err(env.misc_error(Desc::parts(vec![
            "There's no iteration in context that uses loop variable ".into(),
            jquote(var),
            ".".into(),
        ])));
    };
    let (index, has_next) = {
        let c = ctx.borrow();
        (c.index, c.has_next)
    };
    match name {
        "index" => Ok(Some(SimpleNumber::model(index as i32))),
        "counter" => Ok(Some(SimpleNumber::model(index as i32 + 1))),
        "has_next" => bool_result(has_next),
        "is_first" => bool_result(index == 0),
        "is_last" => bool_result(!has_next),
        "item_parity" => string_result(if index % 2 == 0 { "odd" } else { "even" }),
        "item_parity_cap" => string_result(if index % 2 == 0 { "Odd" } else { "Even" }),
        "is_odd_item" => bool_result(index % 2 == 0),
        "is_even_item" => bool_result(index % 2 != 0),
        "item_cycle" => {
            Ok(Some(method("freemarker.core.BuiltInsForLoopVariables$item_cycleBI$BIMethod", move |args| {
                arg_count("?item_cycle", &args, 1, usize::MAX)?;
                let a = args[index % args.len()].clone();
                if a.is_none() {
                    return Err(ModelError::core(format!(
                        "?item_cycle(...) argument #{} can't be null.",
                        index % args.len() + 1
                    )));
                }
                Ok(a)
            })))
        }
        _ => unreachable!(),
    }
}

/// `AbstractTruncateBI`'s method: `?truncate`, `?truncate_w`, `?truncate_c` (string terminator) and their `_m`
/// variants (string or markup terminator), with the `truncate_builtin_algorithm` (`name` is the snake case name).
fn truncate_method(
    name: &str,
    mname: String,
    s: String,
    algorithm: crate::engine::truncate::DefaultTruncateBuiltinAlgorithm,
) -> Model {
    let n = name.to_string();
    let allow_markup_terminator = name.ends_with("_m");
    method("freemarker.core.BuiltInsForStringsBasic$AbstractTruncateBI$1", move |args| {
        let m = mname.as_str();
        arg_count(m, &args, 1, 3)?;
        let max_length = number_arg(m, &args, 0)?.to_i32();
        if max_length < 0 {
            return Err(ModelError::core(format!("{m}(...) argument #1 can't be negative.")));
        }
        let (terminator, terminator_length) = if args.len() > 1 {
            let terminator = args[1].clone();
            if terminator.as_ref().and_then(|t| t.as_scalar()).is_none() {
                if allow_markup_terminator {
                    if terminator.as_ref().and_then(|t| t.as_markup()).is_none() {
                        return Err(arg_type_error(m, 1, "string or markup output", terminator.as_ref()));
                    }
                } else {
                    return Err(arg_type_error(m, 1, "string", terminator.as_ref()));
                }
            }
            let terminator_length = if args.len() > 2 { Some(number_arg(m, &args, 2)?.to_i32()) } else { None };
            if terminator_length.is_some_and(|l| l < 0) {
                return Err(ModelError::core(format!("{m}(...) argument #3 can't be negative.")));
            }
            (terminator, terminator_length)
        } else {
            (None, None)
        };
        let r = match n.as_str() {
            "truncate" => algorithm.truncate(&s, max_length, terminator, terminator_length),
            "truncate_w" => algorithm.truncate_w(&s, max_length, terminator, terminator_length),
            "truncate_c" => algorithm.truncate_c(&s, max_length, terminator, terminator_length),
            "truncate_m" => algorithm.truncate_m(&s, max_length, terminator, terminator_length),
            "truncate_w_m" => algorithm.truncate_wm(&s, max_length, terminator, terminator_length),
            _ => algorithm.truncate_cm(&s, max_length, terminator, terminator_length),
        };
        // The algorithm's `IllegalArgumentException`s, which the checks above leave unreachable.
        r.map(Some).map_err(|e| ModelError::unchecked("java.lang.IllegalArgumentException", e))
    })
}

fn string_method(name: &str, mname: String, s: String) -> R<Model> {
    let n = name.to_string();
    let class: &'static str = match name {
        "split" => "freemarker.core.BuiltInsForStringsBasic$split_BI$SplitMethod",
        "replace" => "freemarker.core.BuiltInsForStringsRegexp$replace_reBI$ReplaceMethod",
        _ => "freemarker.core.BuiltInsForStringsBasic$BIMethod",
    };
    let f = move |args: Args| {
        let m = mname.as_str();
        match n.as_str() {
            "starts_with" | "ends_with" | "contains" => {
                arg_count(m, &args, 1, 1)?;
                let a = string_arg(m, &args, 0)?;
                let r = match n.as_str() {
                    "starts_with" => s.starts_with(&a),
                    "ends_with" => s.ends_with(&a),
                    _ => s.contains(&a),
                };
                Ok(Some(BooleanValue::model(r)))
            }
            "index_of" | "last_index_of" => {
                arg_count(m, &args, 1, 2)?;
                let a = string_arg(m, &args, 0)?;
                let r = if n == "index_of" {
                    let from = if args.len() > 1 { number_arg(m, &args, 1)?.to_i32().max(0) as usize } else { 0 };
                    utf16_index_of(&s, &a, from)
                } else {
                    let from = if args.len() > 1 { number_arg(m, &args, 1)?.to_i32() } else { i32::MAX };
                    if from < 0 { None } else { utf16_last_index_of(&s, &a, from as usize) }
                };
                Ok(Some(SimpleNumber::model(r.map(|x| x as i32).unwrap_or(-1))))
            }
            "ensure_starts_with" => {
                // With a second argument the first one is a regular expression unless the flags say otherwise.
                arg_count(m, &args, 1, 3)?;
                let checked = string_arg(m, &args, 0)?;
                let (starts, added) = if args.len() > 1 {
                    let added = string_arg(m, &args, 1)?;
                    let fl = if args.len() > 2 { parse_flags(&string_arg(m, &args, 2)?) } else { RE_FLAG_REGEXP };
                    let starts = if fl & RE_FLAG_REGEXP == 0 {
                        check_only_non_regexp_flags(m, fl)?;
                        if has_flag(fl, regex::CASE_INSENSITIVE) {
                            lower(&s).starts_with(&lower(&checked))
                        } else {
                            s.starts_with(&checked)
                        }
                    } else {
                        get_pattern(&checked, fl)?.looking_at(&s)?.is_some()
                    };
                    (starts, added)
                } else {
                    (s.starts_with(&checked), checked)
                };
                Ok(Some(SimpleScalar::model(if starts { s.clone() } else { format!("{added}{s}") })))
            }
            "ensure_ends_with" => {
                arg_count(m, &args, 1, 1)?;
                let a = string_arg(m, &args, 0)?;
                Ok(Some(SimpleScalar::model(if s.ends_with(&a) { s.clone() } else { format!("{s}{a}") })))
            }
            "remove_beginning" => {
                arg_count(m, &args, 1, 1)?;
                let a = string_arg(m, &args, 0)?;
                Ok(Some(SimpleScalar::model(s.strip_prefix(a.as_str()).unwrap_or(&s))))
            }
            "remove_ending" => {
                arg_count(m, &args, 1, 1)?;
                let a = string_arg(m, &args, 0)?;
                Ok(Some(SimpleScalar::model(s.strip_suffix(a.as_str()).unwrap_or(&s))))
            }
            "keep_before" | "keep_after" | "keep_before_last" | "keep_after_last" => {
                arg_count(m, &args, 1, 2)?;
                let a = string_arg(m, &args, 0)?;
                let fl = if args.len() > 1 { parse_flags(&string_arg(m, &args, 1)?) } else { 0 };
                let last = n.ends_with("_last");
                if fl & RE_FLAG_REGEXP != 0 {
                    let before = n.starts_with("keep_before");
                    let r = if last && a.is_empty() {
                        if before { s.as_str() } else { "" }
                    } else {
                        let p = get_pattern(&a, fl)?;
                        let found = if last { find_last(&p, &s)? } else { p.find_at(&s, 0)? };
                        match (before, found) {
                            (true, Some(x)) => &s[..x.start()],
                            (true, None) => s.as_str(),
                            (false, Some(x)) => &s[x.end()..],
                            (false, None) => "",
                        }
                    };
                    return Ok(Some(SimpleScalar::model(r)));
                }
                check_only_non_regexp_flags(m, fl)?;
                let ci = has_flag(fl, regex::CASE_INSENSITIVE);
                let (hay, needle) = if ci { (lower(&s), lower(&a)) } else { (s.clone(), a.clone()) };
                let pos = if last {
                    utf16_last_index_of(&hay, &needle, usize::MAX)
                } else {
                    utf16_index_of(&hay, &needle, 0)
                };
                let len = utf16_len(&s);
                let r = match (n.as_str(), pos) {
                    ("keep_before" | "keep_before_last", Some(p)) => utf16_sub(&s, 0, p),
                    ("keep_before" | "keep_before_last", None) => s.clone(),
                    (_, Some(p)) => utf16_sub(&s, p + utf16_len(&a), len),
                    (_, None) => String::new(),
                };
                Ok(Some(SimpleScalar::model(r)))
            }
            "split" => {
                arg_count(m, &args, 1, 2)?;
                let sep = string_arg(m, &args, 0)?;
                let fl = if args.len() > 1 { parse_flags(&string_arg(m, &args, 1)?) } else { 0 };
                let parts = if fl & RE_FLAG_REGEXP == 0 {
                    split(&s, &sep, has_flag(fl, regex::CASE_INSENSITIVE))
                } else {
                    get_pattern(&sep, fl)?.split(&s, 0)?
                };
                Ok(Some(SimpleSequence::with_class(
                    parts.into_iter().map(|p| Some(SimpleScalar::model(p))).collect(),
                    "freemarker.core.NativeStringArraySequence",
                )))
            }
            "replace" => {
                arg_count(m, &args, 2, 3)?;
                let a = string_arg(m, &args, 0)?;
                let b = string_arg(m, &args, 1)?;
                let fl = if args.len() > 2 { parse_flags(&string_arg(m, &args, 2)?) } else { 0 };
                let first_only = fl & RE_FLAG_FIRST_ONLY != 0;
                let r = if fl & RE_FLAG_REGEXP == 0 {
                    replace(&s, &a, &b, has_flag(fl, regex::CASE_INSENSITIVE), first_only)
                } else {
                    get_pattern(&a, fl)?.replace(&s, &b, !first_only)?
                };
                Ok(Some(SimpleScalar::model(r)))
            }
            "substring" => {
                arg_count(m, &args, 1, 2)?;
                let len = utf16_len(&s) as i64;
                let invalid = |idx: usize, d: String| {
                    ModelError::core(format!("{m}(...) argument #{} had invalid value: {d}", idx + 1))
                };
                let from = number_arg(m, &args, 0)?.to_i32() as i64;
                if from < 0 {
                    return Err(invalid(0, format!("The index must be at least 0, but was {from}.")));
                } else if from > len {
                    return Err(invalid(
                        0,
                        format!(
                            "The index mustn't be greater than the length of the string, {len}, but it was {from}."
                        ),
                    ));
                }
                let to = if args.len() > 1 {
                    let to = number_arg(m, &args, 1)?.to_i32() as i64;
                    if to < 0 {
                        return Err(invalid(1, format!("The index must be at least 0, but was {to}.")));
                    } else if to > len {
                        return Err(invalid(
                            1,
                            format!(
                                "The index mustn't be greater than the length of the string, {len}, but it was {to}."
                            ),
                        ));
                    }
                    if from > to {
                        return Err(ModelError::core(format!(
                            "{m}(...) arguments have invalid value: The begin index argument, {from}, shouldn't be greater than the end index argument, {to}."
                        )));
                    }
                    to
                } else {
                    len
                };
                Ok(Some(SimpleScalar::model(utf16_sub(&s, from as usize, to as usize))))
            }
            "left_pad" | "right_pad" => {
                arg_count(m, &args, 1, 2)?;
                let width = number_arg(m, &args, 0)?.to_i32();
                let filling = opt_string_arg(m, &args, 1)?.unwrap_or_else(|| " ".into());
                if filling.is_empty() {
                    return Err(ModelError::core(format!("{m}(...) argument #2 can't be a 0-length string.")));
                }
                let len = utf16_len(&s) as i32;
                if width <= len {
                    return Ok(Some(SimpleScalar::model(s.clone())));
                }
                let need = (width - len) as usize;
                let f: Vec<char> = filling.chars().collect();
                let r = if n == "left_pad" {
                    let mut pad = String::new();
                    for i in 0..need {
                        pad.push(f[i % f.len()]);
                    }
                    format!("{pad}{s}")
                } else {
                    let mut pad = String::new();
                    for i in 0..need {
                        pad.push(f[(len as usize + i) % f.len()]);
                    }
                    format!("{s}{pad}")
                };
                Ok(Some(SimpleScalar::model(r)))
            }
            _ => unreachable!(),
        }
    };
    // `?split` and `?replace` are `TemplateMethodModel`s (string arguments), the others `...Ex`.
    Ok(if matches!(name, "split" | "replace") { strings_method(class, f) } else { method(class, f) })
}

/// `?sort` / `?sort_by(keys)`.
fn sort(env: &Environment, m: &Model, keys: Option<&[String]>) -> R<Model> {
    sort_items(m, keys).map(|x| x.unwrap()).map_err(|e| env.model_error(e))
}

fn sort_items(m: &Model, keys: Option<&[String]>) -> ModelResult<Option<Model>> {
    let seq = m.as_sequence().unwrap();
    let n = seq.size()?;
    if n == 0 {
        return Ok(Some(m.clone()));
    }
    let start = |nk: usize, i: usize| {
        format!(
            "{} failed at sequence index {i}{}",
            if nk == 0 { "?sort" } else { "?sort_by(...)" },
            if i == 0 { ": " } else { " (0-based): " }
        )
    };
    let nk = keys.map(|k| k.len()).unwrap_or(0);
    #[derive(Clone, Copy, PartialEq)]
    enum KT {
        Str,
        Num,
        Date,
        Bool,
    }
    let mut kt: Option<KT> = None;
    let mut kvps: Vec<(KeyVal, Option<Model>)> = Vec::with_capacity(n);
    enum KeyVal {
        S(String),
        N(Number),
        D(i64),
        B(bool),
    }
    for i in 0..n {
        let item = seq.get(i)?;
        let mut key = item.clone();
        for (ki, kname) in keys.unwrap_or(&[]).iter().enumerate() {
            let h = key.as_ref().and_then(|k| k.as_hash());
            match h {
                None => {
                    let what = if ki == 0 {
                        "Sequence items must be hashes when using ?sort_by. ".to_string()
                    } else {
                        format!("The {}", jquote(&keys.unwrap()[ki - 1]))
                    };
                    return Err(ModelError::core(format!(
                        "{}{what} subvariable is not a hash, so ?sort_by can't proceed with getting the {} subvariable.",
                        start(nk, i),
                        jquote(kname)
                    )));
                }
                Some(h) => key = h.get(kname)?,
            }
            if key.is_none() {
                return Err(ModelError::core(format!(
                    "{}The {} subvariable was null or missing.",
                    start(nk, i),
                    jquote(kname)
                )));
            }
        }
        let k = key.unwrap();
        if kt.is_none() {
            kt = if k.as_scalar().is_some() {
                Some(KT::Str)
            } else if k.as_number().is_some() {
                Some(KT::Num)
            } else if k.as_date().is_some() {
                Some(KT::Date)
            } else if k.as_boolean().is_some() {
                Some(KT::Bool)
            } else {
                return Err(ModelError::core(format!(
                    "{}Values used for sorting must be numbers, strings, date/times or booleans.",
                    start(nk, i)
                )));
            };
        }
        let incons = |a: &str, b: &str| {
            let (v, vs) = if nk == 0 { ("value", "values") } else { ("key value", "key values") };
            ModelError::core(format!(
                "{}All {vs} in the sequence must be {b}, because the first {v} was that. However, the {v} of the \
                 current item isn't a {a} but a {}.",
                start(nk, i),
                ftl_type_description(Some(k.as_ref()))
            ))
        };
        let kv = match kt.unwrap() {
            KT::Str => match k.as_scalar() {
                Some(s) => KeyVal::S(s.get_as_string()?.unwrap_or_default()),
                None => return Err(incons("string", "strings")),
            },
            KT::Num => match k.as_number() {
                Some(x) => KeyVal::N(x.get_as_number()?),
                None => return Err(incons("number", "numbers")),
            },
            KT::Date => match k.as_date() {
                Some(x) => KeyVal::D(x.get_as_millis()?),
                None => return Err(incons("date/time", "date/times")),
            },
            KT::Bool => match k.as_boolean() {
                Some(x) => KeyVal::B(x.get_as_boolean()?),
                None => return Err(incons("boolean", "booleans")),
            },
        };
        kvps.push((kv, item));
    }
    let mut err = None;
    kvps.sort_by(|a, b| match (&a.0, &b.0) {
        (KeyVal::S(x), KeyVal::S(y)) => collator_compare(x, y),
        (KeyVal::N(x), KeyVal::N(y)) => x.compare(y).unwrap_or_else(|e| {
            err = Some(e);
            std::cmp::Ordering::Equal
        }),
        (KeyVal::D(x), KeyVal::D(y)) => x.cmp(y),
        (KeyVal::B(x), KeyVal::B(y)) => x.cmp(y),
        _ => std::cmp::Ordering::Equal,
    });
    if let Some(e) = err {
        let st = if nk == 0 { "?sort failed: " } else { "?sort_by(...) failed: " };
        return Err(ModelError::core(format!("{st}Unexpected error while sorting:{e}")));
    }
    Ok(Some(SimpleSequence::with_class(
        kvps.into_iter().map(|(_, v)| v).collect(),
        "freemarker.core.TemplateModelListSequence",
    )))
}

/// `DynamicKeyName.dealWithRangeKey`: `target[range]` on a sequence or a string.
#[allow(clippy::too_many_arguments)]
pub fn slice(
    env: &mut Environment,
    target: &Expr,
    key: &Expr,
    tm: &Model,
    begin: i32,
    step: i32,
    size: Option<usize>,
    right_adaptive: bool,
    slicing_bug: bool,
) -> R<Model> {
    let target_str = if tm.as_sequence().is_some() {
        None
    } else {
        match env.coerce_to_plain_text(Some(tm), target) {
            Ok(s) => Some(s),
            Err(Flow::Error(e)) if e.class == "freemarker.core.NonStringException" => {
                return Err(env.unexpected_type(
                    "freemarker.core.UnexpectedTypeException",
                    target,
                    Some(tm),
                    "sequence or string or something automatically convertible to string (number, date or boolean)",
                    vec![],
                ));
            }
            Err(e) => return Err(e),
        }
    };
    let blamed = |env: &Environment, parts: Vec<String>| -> Flow {
        env.misc_error(Desc::parts(parts).blame(key, env.expr_location(key)))
    };
    let right_unbounded = size.is_none();
    let range_size = size.unwrap_or(0) as i64;
    let is_seq = target_str.is_none();
    if !right_unbounded && range_size == 0 {
        return Ok(if is_seq { SimpleSequence::model(Vec::new()) } else { SimpleScalar::model("") });
    }
    let first = begin as i64;
    if first < 0 {
        return Err(blamed(
            env,
            vec![
                "Negative range start index (".into(),
                first.to_string(),
                ") isn't allowed for a range used for slicing.".into(),
            ],
        ));
    }
    let target_size = match &target_str {
        Some(s) => utf16_len(s) as i64,
        None => tm.as_sequence().unwrap().size().map_err(|e| env.model_error(e))? as i64,
    };
    let (what, unit) = if is_seq { ("sequence", "element(s)") } else { ("string", "character(s)") };
    let right_adaptive = right_adaptive || right_unbounded;
    if if right_adaptive && step == 1 { first > target_size } else { first >= target_size } {
        return Err(blamed(
            env,
            vec![
                "Range start index ".into(),
                first.to_string(),
                format!(" is out of bounds, because the sliced {what} has only {target_size} {unit}. "),
                "(Note that indices are 0-based).".into(),
            ],
        ));
    }
    let result_size: i64 = if !right_unbounded {
        let last = first + (range_size - 1) * step as i64;
        if last < 0 {
            if !right_adaptive {
                return Err(blamed(
                    env,
                    vec![
                        "Negative range end index (".into(),
                        last.to_string(),
                        ") isn't allowed for a range used for slicing.".into(),
                    ],
                ));
            }
            first + 1
        } else if last >= target_size {
            if !right_adaptive {
                return Err(blamed(
                    env,
                    vec![
                        "Range end index ".into(),
                        last.to_string(),
                        format!(
                            " is out of bounds, because the sliced {what} has only {target_size} {unit}. (Note that indices are 0-based)."
                        ),
                    ],
                ));
            }
            (target_size - first).abs()
        } else {
            range_size
        }
    } else {
        target_size - first
    };
    if result_size == 0 {
        return Ok(if is_seq { SimpleSequence::model(Vec::new()) } else { SimpleScalar::model("") });
    }
    match target_str {
        None => {
            let seq = tm.as_sequence().unwrap();
            let mut items = Vec::with_capacity(result_size as usize);
            let mut idx = first;
            for _ in 0..result_size {
                items.push(seq.get(idx as usize).map_err(|e| env.model_error(e))?);
                idx += step as i64;
            }
            Ok(SimpleSequence::model(items))
        }
        Some(s) => {
            let excl_end = if step < 0 && result_size > 1 {
                if !(slicing_bug && result_size == 2) {
                    return Err(blamed(
                        env,
                        vec![
                        "Decreasing ranges aren't allowed for slicing strings (as it would give reversed text). The \
                         index range was: first = "
                            .into(),
                        first.to_string(),
                        ", last = ".into(),
                        (first + (result_size - 1) * step as i64).to_string(),
                    ],
                    ));
                }
                first
            } else {
                first + result_size
            };
            Ok(SimpleScalar::model(utf16_sub(&s, first as usize, excl_end as usize)))
        }
    }
}

#[allow(dead_code)]
fn unused(_: Tip, _: Flow, _: ExprKind) {}

/// `AbstractWithArgsBI._eval`: a method that takes the arguments to add (a sequence, or for macros and directives
/// an extended hash) and gives the callable with them (`new Macro(macro, withArgs)` for macros and functions).
fn with_args_builtin(env: &mut Environment, bi: &BuiltIn, order_last: bool) -> R<Option<Model>> {
    let v = env.eval(&bi.target)?;
    let key = format!("?{}", bi.key);
    let bi_key = bi.key.clone();
    // `newMethodArgMustBeExtendedHashOrSequnceException`.
    let arg_error = |key: &str, a: Option<&Model>| arg_type_error(key, 0, "extended hash or sequence", a);
    let is_hash_ex = |a: &Model| a.as_hash().is_some_and(|h| h.keys().is_some());
    if let Some(mac) = v.as_ref().and_then(macro_of) {
        return Ok(Some(method(
            "freemarker.core.BuiltInsForCallables$AbstractWithArgsBI$BIMethodForMacroAndFunction",
            move |args| {
                if args.len() != 1 {
                    arg_count(&key, &args, 1, 1)?;
                }
                let a = args[0].clone();
                let with = match &a {
                    Some(m) if m.as_sequence().is_some() => {
                        crate::engine::WithArgs { by_name: None, by_position: Some(m.clone()), order_last }
                    }
                    Some(m) if is_hash_ex(m) => {
                        if mac.is_function() {
                            return Err(ModelError::core(format!(
                                "When applied on a function, ?{bi_key} can't have a hash argument. Use a sequence argument."
                            )));
                        }
                        crate::engine::WithArgs { by_name: Some(m.clone()), by_position: None, order_last }
                    }
                    _ => return Err(arg_error(&key, a.as_ref())),
                };
                Ok(Some(Rc::new(crate::engine::MacroModel {
                    elem: mac.elem,
                    template: mac.template.clone(),
                    with_args: Some(Rc::new(with)),
                }) as Model))
            },
        )));
    }
    match &v {
        Some(m) if m.as_directive().is_some() => {
            let directive = m.clone();
            Ok(Some(method(
                "freemarker.core.BuiltInsForCallables$AbstractWithArgsBI$BIMethodForDirective",
                move |args| {
                    if args.len() != 1 {
                        arg_count(&key, &args, 1, 1)?;
                    }
                    let a = args[0].clone();
                    match &a {
                        Some(h) if is_hash_ex(h) => Ok(Some(Rc::new(WithArgsDirective {
                            directive: directive.clone(),
                            with: h.clone(),
                            order_last,
                            key: bi_key.clone(),
                        }) as Model)),
                        Some(s) if s.as_sequence().is_some() => Err(ModelError::core(format!(
                            "When applied on a directive, ?{bi_key}(...) can't have a sequence argument. Use a hash argument."
                        ))),
                        _ => Err(arg_error(&key, a.as_ref())),
                    }
                },
            )))
        }
        Some(m) if m.as_method().is_some() => {
            let inner = m.clone();
            Ok(Some(method("freemarker.core.BuiltInsForCallables$AbstractWithArgsBI$BIMethodForMethod", move |args| {
                if args.len() != 1 {
                    arg_count(&key, &args, 1, 1)?;
                }
                let a = args[0].clone();
                match &a {
                    Some(sq) if sq.as_sequence().is_some() => {
                        let s = sq.as_sequence().unwrap();
                        let mut with = Vec::new();
                        for i in 0..s.size()? {
                            with.push(s.get(i)?);
                        }
                        Ok(Some(Rc::new(WithArgsMethod { inner: inner.clone(), with, order_last }) as Model))
                    }
                    Some(h) if is_hash_ex(h) => Err(ModelError::core(format!(
                        "When applied on a method, ?{bi_key} can't have a hash argument. Use a sequence argument."
                    ))),
                    _ => Err(arg_error(&key, a.as_ref())),
                }
            })))
        }
        _ => Err(env.unexpected_type(
            "freemarker.core.UnexpectedTypeException",
            &bi.target,
            v.as_ref(),
            "macro, function, directive, or method",
            vec![],
        )),
    }
}

/// `BIMethodForMethod`'s result: the method with the `?with_args` arguments before (or with `?with_args_last` after)
/// the call's own.
pub(crate) struct WithArgsMethod {
    inner: Model,
    with: Vec<Option<Model>>,
    order_last: bool,
}

impl WithArgsMethod {
    /// `exec` as called from a method call expression, where `Environment.getCurrentEnvironment()` is `env`: a legacy
    /// method's `?with_args` arguments become strings as `argValueToString` makes them (`coerceModelToPlainText`, so
    /// numbers in the `number_format`).
    pub(crate) fn exec_in(&self, env: &Environment, args: Args) -> R<Option<Model>> {
        let inner = self.inner.as_method().unwrap();
        if !inner.wants_strings() {
            return inner.exec(self.merge(self.with.clone(), args)).map_err(|e| env.model_error(e));
        }
        let mut with = Vec::with_capacity(self.with.len());
        for v in &self.with {
            with.push(match v {
                None => None,
                Some(m) if m.as_scalar().is_some() => Some(SimpleScalar::model(
                    m.as_scalar().unwrap().get_as_string().map_err(|e| env.model_error(e))?.unwrap_or_default(),
                )),
                Some(m) => {
                    let s = if let Some(n) = m.as_number() {
                        let n = n.get_as_number().map_err(|e| env.model_error(e))?;
                        Some(env.format_number(&n, None)?)
                    } else {
                        env.coerce_textual_common(m, None, false)?
                    };
                    match s {
                        Some(s) => Some(SimpleScalar::model(s)),
                        None => {
                            return Err(env.model_error(ModelError::core(format!(
                                "Failed to convert method argument to string. Argument type was: {}",
                                ftl_type_description(Some(m.as_ref()))
                            ))));
                        }
                    }
                }
            });
        }
        inner.exec(self.merge(with, args)).map_err(|e| env.model_error(e))
    }

    fn merge(&self, with: Vec<Option<Model>>, args: Args) -> Args {
        let mut all = Vec::with_capacity(with.len() + args.len());
        if self.order_last {
            all.extend(args);
            all.extend(with);
        } else {
            all.extend(with);
            all.extend(args);
        }
        all
    }
}

impl TemplateModel for WithArgsMethod {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
    fn class_name(&self) -> &str {
        if self.inner.as_method().unwrap().wants_strings() {
            "freemarker.core.BuiltInsForCallables$AbstractWithArgsBI$BIMethodForMethod$2"
        } else {
            "freemarker.core.BuiltInsForCallables$AbstractWithArgsBI$BIMethodForMethod$1"
        }
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for WithArgsMethod {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let inner = self.inner.as_method().unwrap();
        let mut with = self.with.clone();
        if inner.wants_strings() {
            // `argValueToString`: a legacy method gets strings.
            for v in with.iter_mut() {
                if let Some(m) = v.as_ref() {
                    let s = if let Some(sc) = m.as_scalar() {
                        sc.get_as_string()?.unwrap_or_default()
                    } else if let Some(n) = m.as_number() {
                        n.get_as_number()?.to_java_string()
                    } else {
                        return Err(ModelError::core(format!(
                            "Failed to convert method argument to string. Argument type was: {}",
                            ftl_type_description(Some(m.as_ref()))
                        )));
                    };
                    *v = Some(SimpleScalar::model(s));
                }
            }
        }
        inner.exec(self.merge(with, args))
    }
    fn wants_strings(&self) -> bool {
        self.inner.as_method().unwrap().wants_strings()
    }
}

/// `BIMethodForDirective`'s result: the directive with the `?with_args` named arguments, the call's own overriding
/// them (or with `?with_args_last` only filling in what the call doesn't pass).
struct WithArgsDirective {
    directive: Model,
    with: Model,
    order_last: bool,
    key: String,
}

impl TemplateModel for WithArgsDirective {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltInsForCallables$AbstractWithArgsBI$BIMethodForDirective$1"
    }
    fn as_directive(&self) -> Option<&dyn crate::engine::DirectiveModel> {
        Some(self)
    }
}

impl crate::engine::DirectiveModel for WithArgsDirective {
    fn execute(&self, call: &mut crate::engine::DirectiveCall<'_, '_>) -> Result<(), Flow> {
        let pairs = crate::engine::hash_pairs(&self.with).map_err(|e| call.env.model_error(e))?;
        let mut with = Vec::new();
        for (k, v) in pairs {
            let name = match k.as_ref().and_then(|k| k.as_scalar()) {
                Some(s) => s.get_as_string().map_err(|e| call.env.model_error(e))?.unwrap_or_default(),
                None => {
                    return Err(call.env.model_error(ModelError::core(format!(
                        "Expected string keys in the ?{}(...) arguments, but one of the keys was {}.",
                        self.key,
                        a_or_an(&ftl_type_description(k.as_ref().map(|k| k.as_ref())))
                    ))));
                }
            };
            with.push((name, v));
        }
        let orig = std::mem::take(&mut call.params);
        let mut merged: indexmap::IndexMap<String, Option<Model>> = indexmap::IndexMap::new();
        if self.order_last {
            merged.extend(orig);
            for (k, v) in with {
                merged.entry(k).or_insert(v);
            }
        } else {
            merged.extend(with);
            merged.extend(orig);
        }
        call.params = merged.into_iter().collect();
        self.directive.as_directive().unwrap().execute(call)
    }
}
