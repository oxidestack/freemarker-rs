//! `freemarker.template.utility.StringUtil`: the escaping and quoting functions the engine and its error messages
//! use, under their upstream names.
//!
//! Java's `null` arguments and `Object` overloads have no counterpart; an `IllegalArgumentException` is an `Err`.

pub use crate::ast::{ftl_quote, ftl_string_literal_enc as ftl_string_literal_enc_quoted};
pub use crate::engine::error::jquote_no_xss;
pub use crate::lexer::jquote;
pub use crate::parser::ftl_string_literal_dec;

/// `XMLOrHTMLEnc(s, escGT, escQuot, apos)`: `<` and `&` always; `>` if `esc_gt` or it may end a CDATA section
/// (`maybeCDataEndGT`); `"` if `esc_quot`; `'` as `apos` if given.
fn xml_or_html_enc(s: &str, esc_gt: bool, esc_quot: bool, apos: Option<&str>) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    // The two characters before the current one, for `maybeCDataEndGT`.
    let (mut prev, mut prev2): (Option<char>, Option<char>) = (None, None);
    for c in s.chars() {
        let esc: Option<&str> = match c {
            '<' => Some("&lt;"),
            '>' if esc_gt || prev.is_none() || (prev == Some(']') && (prev2.is_none() || prev2 == Some(']'))) => {
                Some("&gt;")
            }
            '&' => Some("&amp;"),
            '"' if esc_quot => Some("&quot;"),
            '\'' => apos,
            _ => None,
        };
        match esc {
            Some(e) => out.push_str(e),
            None => out.push(c),
        }
        prev2 = prev;
        prev = Some(c);
    }
    out
}

/// `HTMLEnc` (`XMLEncNA`): `'` isn't escaped.
pub fn html_enc(s: &str) -> String {
    xml_or_html_enc(s, true, true, None)
}

/// `XMLEnc`: `'` as `&apos;`.
pub fn xml_enc(s: &str) -> String {
    xml_or_html_enc(s, true, true, Some("&apos;"))
}

/// `XHTMLEnc`: `'` as `&#39;`.
pub fn xhtml_enc(s: &str) -> String {
    xml_or_html_enc(s, true, true, Some("&#39;"))
}

/// `XMLEncQAttr`: for an attribute value in quotation marks; `>` only where it may end a CDATA section.
pub fn xml_enc_q_attr(s: &str) -> String {
    xml_or_html_enc(s, false, true, None)
}

/// `XMLEncNQG`: neither `"` nor `'` is escaped, `>` only where it may end a CDATA section.
pub fn xml_enc_nqg(s: &str) -> String {
    xml_or_html_enc(s, false, false, None)
}

/// `RTFEnc`: `\`, `{` and `}` get a backslash.
pub fn rtf_enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '{' | '}') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `StringUtil.FTLStringLiteralEnc(s)`: both quotation marks escaped.
pub fn ftl_string_literal_enc(s: &str) -> String {
    crate::ast::ftl_string_literal_enc(s, '\0')
}

/// `JsStringEncCompatibility`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsStringEncCompatibility {
    JavaScript,
    Json,
    JavaScriptOrJson,
}

impl JsStringEncCompatibility {
    /// `values()`.
    pub const VALUES: [JsStringEncCompatibility; 3] = [
        JsStringEncCompatibility::JavaScript,
        JsStringEncCompatibility::Json,
        JsStringEncCompatibility::JavaScriptOrJson,
    ];

    /// `isJavaScriptCompatible`.
    pub fn is_java_script_compatible(self) -> bool {
        self != JsStringEncCompatibility::Json
    }

    /// `isJSONCompatible`.
    pub fn is_json_compatible(self) -> bool {
        self != JsStringEncCompatibility::JavaScript
    }
}

/// `JsStringEncQuotation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsStringEncQuotation {
    QuotationMark,
    Apostrophe,
}

/// `jsStringEnc(s, compatibility, quotation)`; `Err` for an apostrophe quotation in a JSON compatible mode.
pub fn js_string_enc(
    s: &str,
    compatibility: JsStringEncCompatibility,
    quotation: Option<JsStringEncQuotation>,
) -> Result<String, String> {
    let q = match quotation {
        None => None,
        Some(JsStringEncQuotation::Apostrophe) if compatibility.is_json_compatible() => {
            return Err("JSON compatible mode doesn't allow quotationMode=APOSTROPHE".into());
        }
        Some(JsStringEncQuotation::Apostrophe) => Some('\''),
        Some(JsStringEncQuotation::QuotationMark) => Some('"'),
    };
    Ok(crate::engine::builtins::js_string_enc_full(
        s,
        compatibility.is_java_script_compatible(),
        compatibility.is_json_compatible(),
        q,
    ))
}

/// `jsStringEnc(s, json)`: `JSON` or `JAVA_SCRIPT`, unquoted.
pub fn js_string_enc_legacy(s: &str, json: bool) -> String {
    crate::engine::builtins::js_string_enc(s, json)
}

/// `javaScriptStringEnc`.
pub fn java_script_string_enc(s: &str) -> String {
    crate::engine::builtins::js_string_enc(s, false)
}
