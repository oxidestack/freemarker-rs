//! `freemarker.template.utility.StringUtilTest` (`test/template/utility/StringUtilTest.java`): the escaping and
//! quoting functions, as unit tests of their Rust ports ([`freemarker::string_util`]); not a `TemplateTest`.
//!
//! `assertSame(s, enc(s))` (the same `String` object back when nothing is escaped) is checked as equality. The
//! `XHTMLEnc(in, Writer)` and similar overloads write what the `String` overloads return, so they are the same call
//! here. `jsStringEnc(s, boolean)` is [`js_string_enc_legacy`].
//!
//! Ported 17 of 21 upstream methods; 17 pass. Not ported (`docs/upstream-tests.md`
//! §4):
//! - `testSameStringsReturned`: it only checks object identity (`==`) of `jsStringEnc`'s result.
//! - `testTrim`, `testIsTrimmedToEmpty`: internal `char[]` helpers of `StringUtil` with no counterpart.
//! - `testGlobToRegularExpression`: used only by the template configuration matchers (`FileNameGlobMatcher`), which
//!   freemarker-rs doesn't port.
//!
//! In `testJQuote` and `testJQuoteNoXSS`, the `jQuote(null)` assertions (`"null"`) are not ported: the Rust functions
//! take a `&str`, which can't be `null`. `jQuote(Integer.valueOf(123))` quotes `toString()`, so it is the string
//! `"123"` here.

use freemarker::string_util::{
    JsStringEncCompatibility, JsStringEncQuotation, ftl_quote, ftl_string_literal_dec, ftl_string_literal_enc,
    ftl_string_literal_enc_quoted, html_enc, java_script_string_enc, jquote, jquote_no_xss, js_string_enc,
    js_string_enc_legacy, rtf_enc, xhtml_enc, xml_enc, xml_enc_nqg, xml_enc_q_attr,
};

use JsStringEncCompatibility::{JavaScript as JAVA_SCRIPT, JavaScriptOrJson as JAVA_SCRIPT_OR_JSON, Json as JSON};
use JsStringEncQuotation::{Apostrophe as APOSTROPHE, QuotationMark as QUOTATION_MARK};

#[test]
fn test_java_script_string_enc_v2319() {
    assert_eq!("\\n\\r\\f\\b\\t\\x00\\x19", java_script_string_enc("\n\r\u{c}\u{8}\t\u{0}\u{19}"));
}

#[test]
fn test_control_chars() {
    assert_esc(
        "\n\r\u{c}\u{8}\t \u{0}\u{19}\u{1F} \u{7F}\u{80}\u{9F} \u{2028}\u{2029}",
        "\\n\\r\\f\\b\\t \\x00\\x19\\x1F \\x7F\\x80\\x9F \\u2028\\u2029",
        "\\n\\r\\f\\b\\t \\u0000\\u0019\\u001F \\u007F\\u0080\\u009F \\u2028\\u2029",
    );
}

#[test]
fn test_html_chars() {
    assert_esc(
        "<safe>/>->]> </foo> <!-- --> <![CDATA[ ]]> <?php?>",
        "<safe>/>->]> <\\/foo> \\x3C!-- --\\> \\x3C![CDATA[ ]]\\> \\x3C?php?>",
        "<safe>/>->]> <\\/foo> \\u003C!-- --\\u003E \\u003C![CDATA[ ]]\\u003E \\u003C?php?>",
    );
    assert_esc("<!c", "\\x3C!c", "\\u003C!c");
    assert_esc("c<!", "c\\x3C!", "c\\u003C!");
    assert_esc("c<", "c\\x3C", "c\\u003C");
    assert_esc("c<c", "c<c", "c<c");
    assert_esc("<c", "<c", "<c");
    assert_esc(">", "\\>", "\\u003E");
    assert_esc("->", "-\\>", "-\\u003E");
    assert_esc("-->", "--\\>", "--\\u003E");
    assert_esc("c-->", "c--\\>", "c--\\u003E");
    assert_esc("-->c", "--\\>c", "--\\u003Ec");
    assert_esc("]>", "]\\>", "]\\u003E");
    assert_esc("]]>", "]]\\>", "]]\\u003E");
    assert_esc("c]]>", "c]]\\>", "c]]\\u003E");
    assert_esc("]]>c", "]]\\>c", "]]\\u003Ec");
    assert_esc("c->", "c->", "c->");
    assert_esc("c>", "c>", "c>");
    assert_esc("-->", "--\\>", "--\\u003E");
    assert_esc("/", "\\/", "\\/");
    assert_esc("/c", "\\/c", "\\/c");
    assert_esc("</", "<\\/", "<\\/");
    assert_esc("</c", "<\\/c", "<\\/c");
    assert_esc("c/", "c/", "c/");
}

#[test]
fn test_js_chars() {
    assert_esc("\"", "\\\"", "\\\"");
    assert_esc("'", "\\'", "'");
    assert_esc("\\", "\\\\", "\\\\");
}

#[test]
fn test_one_offs() {
    assert_esc("c\"c\"cc\"\"c", "c\\\"c\\\"cc\\\"\\\"c", "c\\\"c\\\"cc\\\"\\\"c");
    assert_esc("\"c\"cc\"", "\\\"c\\\"cc\\\"", "\\\"c\\\"cc\\\"");
    assert_esc("c/c/cc//c", "c/c/cc//c", "c/c/cc//c");
    assert_esc("c<c<cc<<c", "c<c<cc<<c", "c<c<cc<<c");
    assert_esc("/<", "\\/\\x3C", "\\/\\u003C");
    assert_esc(">", "\\>", "\\u003E");
    assert_esc("]>", "]\\>", "]\\u003E");
    assert_esc("->", "-\\>", "-\\u003E");
}

#[test]
fn test_ftl_escaping() {
    assert_ftl_esc("", "", "", "", "\"\"");
    assert_ftl_esc("\'", "\\'", "'", "\\'", "\"'\"");
    assert_ftl_esc("\"", "\\\"", "\\\"", "\"", "'\"'");
    assert_ftl_esc("\"", "\\\"", "\\\"", "\"", "'\"'");
    assert_ftl_esc("foo", "foo", "foo", "foo", "\"foo\"");
    assert_ftl_esc("foo's", "foo\\'s", "foo's", "foo\\'s", "\"foo's\"");
    assert_ftl_esc("foo \"", "foo \\\"", "foo \\\"", "foo \"", "'foo \"'");
    assert_ftl_esc("foo's \"", "foo\\'s \\\"", "foo's \\\"", "foo\\'s \"", "\"foo's \\\"\"");
    assert_ftl_esc("foo\nb\u{0}c", "foo\\nb\\x0000c", "foo\\nb\\x0000c", "foo\\nb\\x0000c", "\"foo\\nb\\x0000c\"");
}

#[track_caller]
fn assert_esc(s: &str, java_script: &str, json: &str) {
    assert_eq!(java_script, js_string_enc_legacy(s, false));
    assert_eq!(json, js_string_enc_legacy(s, true));
}

#[track_caller]
fn assert_ftl_esc(s: &str, part_any: &str, part_quot: &str, part_apos: &str, quoted: &str) {
    assert_eq!(part_any, ftl_string_literal_enc(s));
    assert_eq!(part_quot, ftl_string_literal_enc_quoted(s, '"'));
    assert_eq!(part_apos, ftl_string_literal_enc_quoted(s, '\''));
    assert_eq!(quoted, ftl_quote(s));
}

#[test]
fn test_j_quote() {
    assert_eq!("\"foo\"", jquote("foo"));
    assert_eq!("\"123\"", jquote(&123.to_string()));
    assert_eq!("\"foo's \\\"bar\\\"\"", jquote("foo's \"bar\""));
    assert_eq!("\"\\n\\r\\t\\u0001\"", jquote("\n\r\t\u{1}"));
    assert_eq!("\"<\\nb\\rc\\td\\u0001>\"", jquote("<\nb\rc\td\u{1}>"));
}

#[test]
fn test_j_quote_no_xss() {
    assert_eq!("\"foo\"", jquote_no_xss("foo"));
    assert_eq!("\"123\"", jquote_no_xss(&123.to_string()));
    assert_eq!("\"foo's \\\"bar\\\"\"", jquote_no_xss("foo's \"bar\""));
    assert_eq!("\"\\n\\r\\t\\u0001\"", jquote_no_xss("\n\r\t\u{1}"));
    assert_eq!("\"\\u003C\\nb\\rc\\td\\u0001>\"", jquote_no_xss("<\nb\rc\td\u{1}>"));
    assert_eq!("\"\\u003C\\nb\\rc\\td\\u0001>\"", jquote_no_xss("<\nb\rc\td\u{1}>"));
}

#[test]
fn test_ftl_string_literal_enc() {
    assert_eq!("", ftl_string_literal_enc(""));
    assert_eq!("abc", ftl_string_literal_enc("abc"));
    assert_eq!("{", ftl_string_literal_enc("{"));
    assert_eq!("a{b}c", ftl_string_literal_enc("a{b}c"));
    assert_eq!("a#b", ftl_string_literal_enc("a#b"));
    assert_eq!("a$b", ftl_string_literal_enc("a$b"));
    assert_eq!("a#\\{b}c", ftl_string_literal_enc("a#{b}c"));
    assert_eq!("a$\\{b}c", ftl_string_literal_enc("a${b}c"));
    assert_eq!("a'c\\\"d", ftl_string_literal_enc_quoted("a'c\"d", '"'));
    assert_eq!("a\\'c\"d", ftl_string_literal_enc_quoted("a'c\"d", '\''));
    assert_eq!("a\\'c\"d", ftl_string_literal_enc_quoted("a'c\"d", '\''));
    assert_eq!("\\n\\r\\t\\f\\x0002\\\\", ftl_string_literal_enc("\n\r\t\u{c}\u{2}\\"));
    assert_eq!("\\l\\g\\a", ftl_string_literal_enc("<>&"));
    assert_eq!("=[\\=]=", ftl_string_literal_enc("=[=]="));
    assert_eq!("[\\=", ftl_string_literal_enc("[="));
}

#[test]
fn test_ftl_string_literal_dec() {
    assert_eq!("", ftl_string_literal_dec("").unwrap());
    assert_eq!("x", ftl_string_literal_dec("x").unwrap());
    assert_eq!("\nq", ftl_string_literal_dec("\\x0Aq").unwrap());
    assert_eq!("\n\r1", ftl_string_literal_dec("\\x0A\\x000D1").unwrap());
    assert_eq!("\n\r\t", ftl_string_literal_dec("\\n\\r\\t").unwrap());
    assert_eq!("${1}#{2}[=3]", ftl_string_literal_dec("$\\{1}#\\{2}[\\=3]").unwrap());
    assert_eq!("{=", ftl_string_literal_dec("\\{\\=").unwrap());
    assert_eq!("\\=", ftl_string_literal_dec("\\\\=").unwrap());

    match ftl_string_literal_dec("\\[") {
        Ok(s) => panic!("no ParseException, got {s:?}"),
        Err(e) => assert!(e.contains("\\["), "{e:?}"),
    }
}

#[test]
fn test_html_enc() {
    assert_eq!("", html_enc(""));
    assert_eq!("asd", html_enc("asd"));

    assert_eq!("a&amp;b&lt;c&gt;d&quot;e'f", html_enc("a&b<c>d\"e'f"));
    assert_eq!("&lt;", html_enc("<"));
    assert_eq!("&lt;a", html_enc("<a"));
    assert_eq!("&lt;a&gt;", html_enc("<a>"));
    assert_eq!("a&gt;", html_enc("a>"));
    assert_eq!("&lt;&gt;", html_enc("<>"));
    assert_eq!("a&lt;&gt;b", html_enc("a<>b"));
}

#[test]
fn test_xhtml_enc() {
    assert_eq!("", xhtml_enc(""));
    assert_eq!("asd", xhtml_enc("asd"));

    assert_eq!("a&amp;b&lt;c&gt;d&quot;e&#39;f", xhtml_enc("a&b<c>d\"e'f"));
    assert_eq!("&lt;", xhtml_enc("<"));
    assert_eq!("&lt;a", xhtml_enc("<a"));
    assert_eq!("&lt;a&gt;", xhtml_enc("<a>"));
    assert_eq!("a&gt;", xhtml_enc("a>"));
    assert_eq!("&lt;&gt;", xhtml_enc("<>"));
    assert_eq!("a&lt;&gt;b", xhtml_enc("a<>b"));
}

#[test]
fn test_xml_enc() {
    assert_eq!("", xml_enc(""));
    assert_eq!("asd", xml_enc("asd"));

    assert_eq!("a&amp;b&lt;c&gt;d&quot;e&apos;f", xml_enc("a&b<c>d\"e'f"));
    assert_eq!("&lt;", xml_enc("<"));
    assert_eq!("&lt;a", xml_enc("<a"));
    assert_eq!("&lt;a&gt;", xml_enc("<a>"));
    assert_eq!("a&gt;", xml_enc("a>"));
    assert_eq!("&lt;&gt;", xml_enc("<>"));
    assert_eq!("a&lt;&gt;b", xml_enc("a<>b"));
}

#[test]
fn test_xml_enc_q_attr() {
    assert_eq!("", xml_enc_q_attr(""));
    assert_eq!("asd", xml_enc_q_attr("asd"));

    assert_eq!("a&amp;b&lt;c>d&quot;e'f", xml_enc_q_attr("a&b<c>d\"e'f"));
    assert_eq!("&lt;", xml_enc_q_attr("<"));
    assert_eq!("&lt;a", xml_enc_q_attr("<a"));
    assert_eq!("&lt;a>", xml_enc_q_attr("<a>"));
    assert_eq!("a>", xml_enc_q_attr("a>"));
    assert_eq!("&lt;>", xml_enc_q_attr("<>"));
    assert_eq!("a&lt;>b", xml_enc_q_attr("a<>b"));
}

#[test]
fn test_xml_enc_nqg() {
    assert_eq!("", xml_enc_nqg(""));
    assert_eq!("asd", xml_enc_nqg("asd"));

    assert_eq!("a&amp;b&lt;c>d\"e'f", xml_enc_nqg("a&b<c>d\"e'f"));
    assert_eq!("&lt;", xml_enc_nqg("<"));
    assert_eq!("&lt;a", xml_enc_nqg("<a"));
    assert_eq!("&lt;a>", xml_enc_nqg("<a>"));
    assert_eq!("a>", xml_enc_nqg("a>"));
    assert_eq!("&lt;>", xml_enc_nqg("<>"));
    assert_eq!("a&lt;>b", xml_enc_nqg("a<>b"));

    assert_eq!("&gt;", xml_enc_nqg(">"));
    assert_eq!("]&gt;", xml_enc_nqg("]>"));
    assert_eq!("]]&gt;", xml_enc_nqg("]]>"));
    assert_eq!("x]]&gt;", xml_enc_nqg("x]]>"));
    assert_eq!("x]>", xml_enc_nqg("x]>"));
    assert_eq!("]x>", xml_enc_nqg("]x>"));
}

#[test]
fn test_rtf_enc() {
    assert_eq!("", rtf_enc(""));
    assert_eq!("asd", rtf_enc("asd"));

    assert_eq!("a\\{b\\}c\\\\d", rtf_enc("a{b}c\\d"));
    assert_eq!("\\{", rtf_enc("{"));
    assert_eq!("\\{a", rtf_enc("{a"));
    assert_eq!("\\{a\\}", rtf_enc("{a}"));
    assert_eq!("a\\}", rtf_enc("a}"));
    assert_eq!("\\{\\}", rtf_enc("{}"));
    assert_eq!("a\\{\\}b", rtf_enc("a{}b"));
}

#[test]
fn js_string_enc_quotation_tests() {
    let enc = |s: &str, c, q| js_string_enc(s, c, q).unwrap();
    for any_compatibility in JsStringEncCompatibility::VALUES {
        let any_json_compatible = if any_compatibility.is_json_compatible() { any_compatibility } else { JSON };

        assert_eq!("", enc("", any_compatibility, None));
        assert_eq!("''", enc("", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"\"", enc("", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("a", enc("a", any_compatibility, None));
        assert_eq!("a", enc("a", any_compatibility, None));
        assert_eq!("'a'", enc("a", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"a\"", enc("a", any_compatibility, Some(QUOTATION_MARK)));

        assert!(js_string_enc("", any_json_compatible, Some(APOSTROPHE)).is_err());

        assert_eq!("a\\'b", enc("a'b", JAVA_SCRIPT, None));
        assert_eq!("a'b", enc("a'b", JSON, None));
        assert_eq!("a\\u0027b", enc("a'b", JAVA_SCRIPT_OR_JSON, None));
        assert_eq!("'a\\'b'", enc("a'b", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"a'b\"", enc("a'b", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("<\\/e>", enc("</e>", any_compatibility, None));
        assert_eq!("'<\\/e>'", enc("</e>", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"<\\/e>\"", enc("</e>", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("\\/e>", enc("/e>", any_compatibility, None));
        assert_eq!("'/e>'", enc("/e>", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"/e>\"", enc("/e>", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("\\>", enc(">", JAVA_SCRIPT, None));
        assert_eq!("\\u003E", enc(">", JSON, None));
        assert_eq!("'>'", enc(">", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\">\"", enc(">", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("-\\>", enc("->", JAVA_SCRIPT, None));
        assert_eq!("-\\u003E", enc("->", JSON, None));
        assert_eq!("'->'", enc("->", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"->\"", enc("->", JAVA_SCRIPT, Some(QUOTATION_MARK)));

        assert_eq!("--\\>", enc("-->", JAVA_SCRIPT, None));
        assert_eq!("--\\u003E", enc("-->", any_json_compatible, None));
        assert_eq!("'--\\>'", enc("-->", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"--\\>\"", enc("-->", JAVA_SCRIPT, Some(QUOTATION_MARK)));
        assert_eq!("\"--\\u003E\"", enc("-->", any_json_compatible, Some(QUOTATION_MARK)));

        assert_eq!("x->", enc("x->", any_compatibility, None));
        assert_eq!("'x->'", enc("x->", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"x->\"", enc("x->", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("\\x3C", enc("<", JAVA_SCRIPT, None));
        assert_eq!("\\u003C", enc("<", JSON, None));
        assert_eq!("'<'", enc("<", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"<\"", enc("<", any_compatibility, Some(QUOTATION_MARK)));

        assert_eq!("\\x3C!", enc("<!", JAVA_SCRIPT, None));
        assert_eq!("\\u003C!", enc("<!", JSON, None));
        assert_eq!("'\\x3C!'", enc("<!", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"\\x3C!\"", enc("<!", JAVA_SCRIPT, Some(QUOTATION_MARK)));
        assert_eq!("\"\\u003C!\"", enc("<!", any_json_compatible, Some(QUOTATION_MARK)));

        assert_eq!("<x", enc("<x", any_compatibility, None));
        assert_eq!("'<x'", enc("<x", JAVA_SCRIPT, Some(APOSTROPHE)));
        assert_eq!("\"<x\"", enc("<x", any_compatibility, Some(QUOTATION_MARK)));
    }
}
