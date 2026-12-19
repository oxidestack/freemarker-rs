//! `?truncate` and its variants: `DefaultTruncateBuiltinAlgorithm` (the `truncate_builtin_algorithm` setting's
//! default implementation of `TruncateBuiltinAlgorithm`), and its HTML/XML helpers.
//!
//! Strings are measured and cut in UTF-16 units, as Java's `String.length()` and `charAt` do. An
//! `IllegalArgumentException` is the `Err` message.

use std::rc::Rc;

use crate::ast::OutputFormat;
use crate::model::{MarkupOutput, Model, SimpleScalar, ftl_type_description};

/// `STANDARD_ASCII_TERMINATOR`.
pub const STANDARD_ASCII_TERMINATOR: &str = "[...]";
/// `STANDARD_UNICODE_TERMINATOR`.
pub const STANDARD_UNICODE_TERMINATOR: &str = "[\u{2026}]";
/// The markup of `STANDARD_M_TERMINATOR` (HTML).
pub const STANDARD_M_TERMINATOR_MARKUP: &str = "<span class='truncateTerminator'>[&#8230;]</span>";
/// `DEFAULT_WORD_BOUNDARY_MIN_LENGTH`.
pub const DEFAULT_WORD_BOUNDARY_MIN_LENGTH: f64 = 0.75;
/// `FALLBACK_M_TERMINATOR_LENGTH`.
const FALLBACK_M_TERMINATOR_LENGTH: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TruncationMode {
    CharBoundary,
    WordBoundary,
    Auto,
}

/// `DefaultTruncateBuiltinAlgorithm`.
#[derive(Clone)]
pub struct DefaultTruncateBuiltinAlgorithm {
    default_terminator: Model,
    default_terminator_length: i32,
    default_terminator_removes_dots: bool,
    default_m_terminator: Option<Model>,
    default_m_terminator_length: Option<i32>,
    default_m_terminator_removes_dots: bool,
    word_boundary_min_length: f64,
    add_space_at_word_boundary: bool,
}

/// `STANDARD_M_TERMINATOR`: a fresh `HTMLOutputFormat.INSTANCE.fromMarkup(...)` of
/// [`STANDARD_M_TERMINATOR_MARKUP`].
pub fn standard_m_terminator() -> MarkupOutput {
    OutputFormat::Html.from_markup(STANDARD_M_TERMINATOR_MARKUP)
}

impl DefaultTruncateBuiltinAlgorithm {
    /// `ASCII_INSTANCE`, the `truncate_builtin_algorithm` setting's default (`Configurable`).
    pub fn ascii_instance() -> DefaultTruncateBuiltinAlgorithm {
        DefaultTruncateBuiltinAlgorithm::new(STANDARD_ASCII_TERMINATOR, Some(standard_m_terminator()), true)
    }

    /// `UNICODE_INSTANCE`.
    pub fn unicode_instance() -> DefaultTruncateBuiltinAlgorithm {
        DefaultTruncateBuiltinAlgorithm::new(STANDARD_UNICODE_TERMINATOR, Some(standard_m_terminator()), true)
    }

    /// `new DefaultTruncateBuiltinAlgorithm(defaultTerminator, defaultMTerminator, addSpaceAtWordBoundary)`, and with
    /// `None` the two-argument constructor.
    pub fn new(
        default_terminator: &str,
        default_m_terminator: Option<MarkupOutput>,
        add_space_at_word_boundary: bool,
    ) -> DefaultTruncateBuiltinAlgorithm {
        DefaultTruncateBuiltinAlgorithm::with_settings(
            default_terminator,
            None,
            None,
            default_m_terminator,
            None,
            None,
            add_space_at_word_boundary,
            None,
        )
        .expect("no word boundary min length given")
    }

    /// The full constructor; `Err` if `word_boundary_min_length` is outside 0.0..=1.0.
    #[allow(clippy::too_many_arguments)]
    pub fn with_settings(
        default_terminator: &str,
        default_terminator_length: Option<i32>,
        default_terminator_removes_dots: Option<bool>,
        default_m_terminator: Option<MarkupOutput>,
        default_m_terminator_length: Option<i32>,
        default_m_terminator_removes_dots: Option<bool>,
        add_space_at_word_boundary: bool,
        word_boundary_min_length: Option<f64>,
    ) -> Result<DefaultTruncateBuiltinAlgorithm, String> {
        let default_terminator_length = default_terminator_length.unwrap_or_else(|| utf16_len(default_terminator));
        let default_terminator_removes_dots =
            default_terminator_removes_dots.unwrap_or_else(|| string_terminator_removes_dots(default_terminator));
        let (m, m_len, m_dots) = match default_m_terminator {
            Some(mo) => {
                let len = default_m_terminator_length.unwrap_or_else(|| m_terminator_length(&mo));
                let dots = default_m_terminator_removes_dots.unwrap_or_else(|| m_terminator_removes_dots(&mo));
                (Some(Rc::new(mo) as Model), Some(len), dots)
            }
            // There's no mTerminator, but these final fields must be set.
            None => (None, None, false),
        };
        let word_boundary_min_length = match word_boundary_min_length {
            None => DEFAULT_WORD_BOUNDARY_MIN_LENGTH,
            Some(w) if !(0.0..=1.0).contains(&w) => {
                return Err("wordBoundaryMinLength must be between 0.0 and 1.0 (inclusive)".into());
            }
            Some(w) => w,
        };
        Ok(DefaultTruncateBuiltinAlgorithm {
            default_terminator: SimpleScalar::model(default_terminator.to_string()),
            default_terminator_length,
            default_terminator_removes_dots,
            default_m_terminator: m,
            default_m_terminator_length: m_len,
            default_m_terminator_removes_dots: m_dots,
            word_boundary_min_length,
            add_space_at_word_boundary,
        })
    }

    /// `truncate`: a string result.
    pub fn truncate(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
    ) -> Result<Model, String> {
        self.unified_truncate(s, max_length, terminator, terminator_length, TruncationMode::Auto, false)
    }

    /// `truncateW`.
    pub fn truncate_w(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
    ) -> Result<Model, String> {
        self.unified_truncate(s, max_length, terminator, terminator_length, TruncationMode::WordBoundary, false)
    }

    /// `truncateC`.
    pub fn truncate_c(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
    ) -> Result<Model, String> {
        self.unified_truncate(s, max_length, terminator, terminator_length, TruncationMode::CharBoundary, false)
    }

    /// `truncateM`: a markup result if the terminator is markup.
    pub fn truncate_m(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
    ) -> Result<Model, String> {
        self.unified_truncate(s, max_length, terminator, terminator_length, TruncationMode::Auto, true)
    }

    /// `truncateWM`.
    pub fn truncate_wm(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
    ) -> Result<Model, String> {
        self.unified_truncate(s, max_length, terminator, terminator_length, TruncationMode::WordBoundary, true)
    }

    /// `truncateCM`.
    pub fn truncate_cm(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
    ) -> Result<Model, String> {
        self.unified_truncate(s, max_length, terminator, terminator_length, TruncationMode::CharBoundary, true)
    }

    /// `getDefaultTerminator`.
    pub fn default_terminator(&self) -> String {
        self.default_terminator.as_scalar().unwrap().get_as_string().unwrap().unwrap_or_default()
    }

    /// `getDefaultTerminatorLength`.
    pub fn default_terminator_length(&self) -> i32 {
        self.default_terminator_length
    }

    /// `getDefaultTerminatorRemovesDots`.
    pub fn default_terminator_removes_dots(&self) -> bool {
        self.default_terminator_removes_dots
    }

    /// `getDefaultMTerminator`.
    pub fn default_m_terminator(&self) -> Option<&Model> {
        self.default_m_terminator.as_ref()
    }

    /// `getDefaultMTerminatorLength`.
    pub fn default_m_terminator_length(&self) -> Option<i32> {
        self.default_m_terminator_length
    }

    /// `getDefaultMTerminatorRemovesDots`.
    pub fn default_m_terminator_removes_dots(&self) -> bool {
        self.default_m_terminator_removes_dots
    }

    /// `getWordBoundaryMinLength`.
    pub fn word_boundary_min_length(&self) -> f64 {
        self.word_boundary_min_length
    }

    /// `getAddSpaceAtWordBoundary`.
    pub fn add_space_at_word_boundary(&self) -> bool {
        self.add_space_at_word_boundary
    }

    fn unified_truncate(
        &self,
        s: &str,
        max_length: i32,
        terminator: Option<Model>,
        terminator_length: Option<i32>,
        mode: TruncationMode,
        allow_markup_result: bool,
    ) -> Result<Model, String> {
        let su: Vec<u16> = s.encode_utf16().collect();
        if su.len() as i64 <= max_length as i64 {
            return Ok(SimpleScalar::model(s.to_string()));
        }
        if max_length < 0 {
            return Err("maxLength can't be negative".into());
        }

        let (terminator, terminator_length, terminator_removes_dots) = match terminator {
            None => {
                if allow_markup_result && let Some(m) = &self.default_m_terminator {
                    (m.clone(), self.default_m_terminator_length.unwrap(), Some(self.default_m_terminator_removes_dots))
                } else {
                    (
                        self.default_terminator.clone(),
                        self.default_terminator_length,
                        Some(self.default_terminator_removes_dots),
                    )
                }
            }
            Some(t) => {
                let len = match terminator_length {
                    Some(l) if l < 0 => return Err("terminatorLength can't be negative".into()),
                    Some(l) => l,
                    None => terminator_length_of(&t)?,
                };
                // Lazily calculated.
                (t, len, None)
            }
        };

        let truncated_s = self.unified_truncate_without_terminator_added(
            &su,
            max_length,
            &terminator,
            terminator_length,
            terminator_removes_dots,
            mode,
        )?;

        // The terminator is always shown, even if with that we exceed maxLength. Otherwise the user couldn't see that
        // the string was truncated.
        let Some(truncated_s) = truncated_s.filter(|t| !t.is_empty()) else {
            return Ok(terminator);
        };
        let truncated_s = String::from_utf16_lossy(&truncated_s);

        if let Some(sc) = terminator.as_scalar() {
            let t = sc.get_as_string().map_err(|e| e.message)?.unwrap_or_default();
            Ok(SimpleScalar::model(truncated_s + &t))
        } else if let Some(markup) = terminator.as_markup() {
            let of = &markup.format;
            Ok(Rc::new(of.concat(&of.from_plain_text_by_escaping(&truncated_s), markup)))
        } else {
            Err(format!("Unsupported terminator type: {}", ftl_type_description(Some(terminator.as_ref()))))
        }
    }

    /// `unifiedTruncateWithoutTerminatorAdded`: the kept part of `s` (plus the word boundary space), or `None`.
    fn unified_truncate_without_terminator_added(
        &self,
        s: &[u16],
        max_length: i32,
        terminator: &Model,
        terminator_length: i32,
        mut terminator_removes_dots: Option<bool>,
        mode: TruncationMode,
    ) -> Result<Option<Vec<u16>>, String> {
        let cb_initial_last_c_idx = max_length - terminator_length - 1;
        let mut cb_last_c_idx = cb_initial_last_c_idx;

        // Why we do this here: If both Word Boundary and Character Boundary truncation will be attempted, then this
        // way we don't have to skip the WS twice.
        cb_last_c_idx = skip_trailing_ws(s, cb_last_c_idx);
        if cb_last_c_idx < 0 {
            return Ok(None);
        }

        if mode == TruncationMode::Auto && self.word_boundary_min_length < 1.0 || mode == TruncationMode::WordBoundary {
            // Do word boundary truncation. Might not be possible due to minLength restriction (see below), in which
            // case truncedS stays null.
            let mut trunced_s: Option<Vec<u16>> = None;
            {
                let word_terminator_length =
                    if self.add_space_at_word_boundary { terminator_length + 1 } else { terminator_length };
                let min_idx = if mode == TruncationMode::Auto {
                    (((max_length as f64 * self.word_boundary_min_length).ceil() as i32) - word_terminator_length - 1)
                        .max(0)
                } else {
                    0
                };

                let mut wb_last_c_idx = (max_length - word_terminator_length - 1).min(cb_last_c_idx);
                let mut following_c_is_ws = if s.len() as i64 > wb_last_c_idx as i64 + 1 {
                    is_ws(s[(wb_last_c_idx + 1) as usize])
                } else {
                    true
                };
                'execute_truncate_wb: while wb_last_c_idx >= min_idx {
                    let cur_c = s[wb_last_c_idx as usize];
                    let cur_c_is_ws = is_ws(cur_c);
                    if !cur_c_is_ws && following_c_is_ws {
                        // Note how we avoid getMTerminatorRemovesDots until we absolutely need its result.
                        if !self.add_space_at_word_boundary && is_dot(cur_c) {
                            let removes = match terminator_removes_dots {
                                Some(r) => r,
                                None => {
                                    let r = terminator_removes_dots_of(terminator);
                                    terminator_removes_dots = Some(r);
                                    r
                                }
                            };
                            if removes {
                                while wb_last_c_idx >= min_idx && is_dot_or_ws(s[wb_last_c_idx as usize]) {
                                    wb_last_c_idx -= 1;
                                }
                                if wb_last_c_idx < min_idx {
                                    break 'execute_truncate_wb;
                                }
                            }
                        }

                        let mut t = s[..(wb_last_c_idx + 1) as usize].to_vec();
                        if self.add_space_at_word_boundary {
                            t.push(b' ' as u16);
                        }
                        trunced_s = Some(t);
                        break 'execute_truncate_wb;
                    }

                    following_c_is_ws = cur_c_is_ws;
                    wb_last_c_idx -= 1;
                }
            }
            if trunced_s.is_some()
                || mode == TruncationMode::WordBoundary
                || mode == TruncationMode::Auto && self.word_boundary_min_length == 0.0
            {
                return Ok(trunced_s);
            }
            // We are in TruncationMode.AUTO. truncateW wasn't possible, so fall back to character boundary
            // truncation.
        }

        // Do character boundary truncation.

        // If the truncation point is a word boundary, and thus we add a space before the terminator, then we may run
        // out of the maxLength by 1. In that case we have to truncate one character earlier.
        if cb_last_c_idx == cb_initial_last_c_idx && self.add_space_at_word_boundary && is_word_end(s, cb_last_c_idx) {
            cb_last_c_idx -= 1;
            if cb_last_c_idx < 0 {
                return Ok(None);
            }
        }

        // Skip trailing WS, also trailing dots if necessary.
        loop {
            let mut skipped_dots = false;
            cb_last_c_idx = skip_trailing_ws(s, cb_last_c_idx);
            if cb_last_c_idx < 0 {
                return Ok(None);
            }
            // Note how we avoid getMTerminatorRemovesDots until we absolutely need its result.
            if is_dot(s[cb_last_c_idx as usize]) && !(self.add_space_at_word_boundary && is_word_end(s, cb_last_c_idx))
            {
                let removes = match terminator_removes_dots {
                    Some(r) => r,
                    None => {
                        let r = terminator_removes_dots_of(terminator);
                        terminator_removes_dots = Some(r);
                        r
                    }
                };
                if removes {
                    cb_last_c_idx = skip_trailing_dots(s, cb_last_c_idx);
                    if cb_last_c_idx < 0 {
                        return Ok(None);
                    }
                    skipped_dots = true;
                }
            }
            if !skipped_dots {
                break;
            }
        }

        let add_word_boundary_space = self.add_space_at_word_boundary && is_word_end(s, cb_last_c_idx);
        let mut truncated_s = s[..(cb_last_c_idx + 1) as usize].to_vec();
        if add_word_boundary_space {
            truncated_s.push(b' ' as u16);
        }
        Ok(Some(truncated_s))
    }
}

fn utf16_len(s: &str) -> i32 {
    s.encode_utf16().count() as i32
}

/// `Character.isWhitespace` of a UTF-16 unit.
fn is_ws(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(crate::engine::java_is_whitespace)
}

/// `getTerminatorLength`. A terminator that's neither a string nor markup is a `ClassCastException` upstream; the
/// built-ins never pass one.
fn terminator_length_of(terminator: &Model) -> Result<i32, String> {
    if let Some(sc) = terminator.as_scalar() {
        return Ok(utf16_len(&sc.get_as_string().map_err(|e| e.message)?.unwrap_or_default()));
    }
    match terminator.as_markup() {
        Some(mo) => Ok(m_terminator_length(mo)),
        None => Err(format!("Unsupported terminator type: {}", ftl_type_description(Some(terminator.as_ref())))),
    }
}

/// `getTerminatorRemovesDots(TemplateModel)`.
fn terminator_removes_dots_of(terminator: &Model) -> bool {
    if let Some(sc) = terminator.as_scalar() {
        return string_terminator_removes_dots(&sc.get_as_string().ok().flatten().unwrap_or_default());
    }
    terminator.as_markup().is_none_or(m_terminator_removes_dots)
}

/// `getTerminatorRemovesDots(String)`.
fn string_terminator_removes_dots(terminator: &str) -> bool {
    terminator.starts_with('.') || terminator.starts_with('\u{2026}')
}

/// `isHTMLOrXML`: `HTMLOutputFormat`, `XMLOutputFormat` and its subclass `XHTMLOutputFormat`.
fn is_html_or_xml(format: &OutputFormat) -> bool {
    matches!(format, OutputFormat::Html | OutputFormat::Xml | OutputFormat::Xhtml)
}

/// `getMTerminatorLength`.
fn m_terminator_length(m_terminator: &MarkupOutput) -> i32 {
    if is_html_or_xml(&m_terminator.format) {
        get_length_without_tags(&m_terminator.markup())
    } else {
        FALLBACK_M_TERMINATOR_LENGTH
    }
}

/// `getMTerminatorRemovesDots`.
fn m_terminator_removes_dots(terminator: &MarkupOutput) -> bool {
    if is_html_or_xml(&terminator.format) { does_html_or_xml_start_with_dot(&terminator.markup()) } else { true }
}

fn skip_trailing_ws(s: &[u16], mut last_c_idx: i32) -> i32 {
    while last_c_idx >= 0 && is_ws(s[last_c_idx as usize]) {
        last_c_idx -= 1;
    }
    last_c_idx
}

fn skip_trailing_dots(s: &[u16], mut last_c_idx: i32) -> i32 {
    while last_c_idx >= 0 && is_dot(s[last_c_idx as usize]) {
        last_c_idx -= 1;
    }
    last_c_idx
}

fn is_word_end(s: &[u16], last_c_idx: i32) -> bool {
    last_c_idx as i64 + 1 >= s.len() as i64 || is_ws(s[(last_c_idx + 1) as usize])
}

fn is_dot(c: u16) -> bool {
    c == b'.' as u16 || c == 0x2026
}

fn is_dot_or_ws(c: u16) -> bool {
    is_dot(c) || is_ws(c)
}

fn starts_with_at(s: &[u16], prefix: &str, i: usize) -> bool {
    let p: Vec<u16> = prefix.encode_utf16().collect();
    i <= s.len() && s[i..].starts_with(&p)
}

/// `getLengthWithoutTags`: the length of a string, ignoring HTML/XML tags and comments; character and entity
/// references count as 1, CDATA sections as their content.
pub fn get_length_without_tags(s: &str) -> i32 {
    // Fixes/improvements here should be also done here: doesHtmlOrXmlStartWithDot
    let s: Vec<u16> = s.encode_utf16().collect();
    let mut result = 0;
    let mut i = 0usize;
    let len = s.len();
    let at = |i: usize, c: u8| s[i] == c as u16;
    while i < len {
        let c = s[i];
        i += 1;
        if c == b'<' as u16 {
            if starts_with_at(&s, "!--", i) {
                // <!--...-->
                i += 3;
                while i + 2 < len && !(at(i, b'-') && at(i + 1, b'-') && at(i + 2, b'>')) {
                    i += 1;
                }
                i += 3;
                if i >= len {
                    break;
                }
            } else if starts_with_at(&s, "![CDATA[", i) {
                // <![CDATA[...]]>
                i += 8;
                while i < len && !(at(i, b']') && i + 2 < len && at(i + 1, b']') && at(i + 2, b'>')) {
                    result += 1;
                    i += 1;
                }
                i += 3;
                if i >= len {
                    break;
                }
            } else {
                // <...>
                while i < len && !at(i, b'>') {
                    i += 1;
                }
                i += 1;
                if i >= len {
                    break;
                }
            }
        } else if c == b'&' as u16 {
            // &...;
            while i < len && !at(i, b';') {
                i += 1;
            }
            i += 1;
            result += 1;
            if i >= len {
                break;
            }
        } else {
            result += 1;
        }
    }
    result
}

/// `doesHtmlOrXmlStartWithDot`: whether the HTML or XML starts with dot or ellipsis, ignoring tags and comments.
pub fn does_html_or_xml_start_with_dot(s: &str) -> bool {
    // Fixes/improvements here should be also done here: getLengthWithoutTags
    let s: Vec<u16> = s.encode_utf16().collect();
    let mut i = 0usize;
    let len = s.len();
    let at = |i: usize, c: u8| s[i] == c as u16;
    while i < len {
        let c = s[i];
        i += 1;
        if c == b'<' as u16 {
            if starts_with_at(&s, "!--", i) {
                // <!--...-->
                i += 3;
                while i + 2 < len && !(at(i, b'-') && at(i + 1, b'-') && at(i + 2, b'>')) {
                    i += 1;
                }
                i += 3;
                if i >= len {
                    break;
                }
            } else if starts_with_at(&s, "![CDATA[", i) {
                // <![CDATA[...]]>
                i += 8;
                if i < len && !(at(i, b']') && i + 2 < len && at(i + 1, b']') && at(i + 2, b'>')) {
                    return is_dot(s[i]);
                }
                i += 3;
                if i >= len {
                    break;
                }
            } else {
                // <...>
                while i < len && !at(i, b'>') {
                    i += 1;
                }
                i += 1;
                if i >= len {
                    break;
                }
            }
        } else if c == b'&' as u16 {
            // &...;
            let start = i;
            while i < len && !at(i, b';') {
                i += 1;
            }
            return is_dot_char_reference(&String::from_utf16_lossy(&s[start..i]));
        } else {
            return is_dot(c);
        }
    }
    false
}

/// `isDotCharReference`: whether the character or entity reference name (without `&` and `;`) is a dot or ellipsis.
pub fn is_dot_char_reference(name: &str) -> bool {
    let u: Vec<u16> = name.encode_utf16().collect();
    if u.len() > 2 && u[0] == b'#' as u16 {
        let char_code = get_code_from_numerical_char_reference_name(name);
        return char_code == 0x2026 || char_code == 0x2e;
    }
    name == "hellip" || name == "period"
}

/// `getCodeFromNumericalCharReferenceName`: the code of `#123` or `#x7B`, or -1 if it's malformed.
pub fn get_code_from_numerical_char_reference_name(name: &str) -> i32 {
    let u: Vec<u16> = name.encode_utf16().collect();
    let c = u[1];
    let hex = c == b'x' as u16 || c == b'X' as u16;
    let mut code: i32 = 0;
    for &c in &u[if hex { 2 } else { 1 }..] {
        code = code.wrapping_mul(if hex { 16 } else { 10 });
        let d = match c {
            0x30..=0x39 => c - 0x30,
            0x61..=0x66 if hex => c - 0x61 + 10,
            0x41..=0x46 if hex => c - 0x41 + 10,
            _ => return -1,
        };
        code = code.wrapping_add(d as i32);
    }
    code
}
