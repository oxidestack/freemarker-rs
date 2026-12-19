//! `freemarker.core.HTMLOutputFormatTest` (`test/core/HTMLOutputFormatTest.java`): `HTMLOutputFormat`, the output
//! format Keycloak gives its `*.ftl` templates, on markup output values.
//!
//! Ported 6 of 9 upstream methods; 6 pass.
//! Not ported (inventory: they check Java model internals): `testFromPlainTextByEscaping`, `testFromMarkup` (that
//! the value keeps the very `String` instance given and leaves the other content null), `testGetMimeType` (Java-only).
//! `assertSame` on strings is compared by value: a Rust `String` has no identity to keep; where upstream uses it to
//! check that the markup is cached, the port checks that the value holds it afterwards.

use freemarker::OutputFormat;
use freemarker::model::MarkupOutput;

const INSTANCE: OutputFormat = OutputFormat::Html;

#[test]
fn test_output_mo() {
    let mut out = String::new();

    INSTANCE.output_markup(&INSTANCE.from_markup("<p>Test "), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("foo & bar "), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("baaz "), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("<b>A</b> <b>B</b> <b>C</b>"), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping(""), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("\"' x's \"y\" \""), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_markup("</p>"), &mut out);

    assert_eq!(
        "<p>Test ".to_string()
            + "foo &amp; bar "
            + "baaz "
            + "&lt;b&gt;A&lt;/b&gt; &lt;b&gt;B&lt;/b&gt; &lt;b&gt;C&lt;/b&gt;"
            + "&quot;&#39; x&#39;s &quot;y&quot; &quot;"
            + "</p>",
        out
    );
}

#[test]
fn test_output_string() {
    let mut out = String::new();

    INSTANCE.output("a", &mut out);
    INSTANCE.output("<", &mut out);
    INSTANCE.output("b'c", &mut out);

    assert_eq!("a&lt;b&#39;c", out);
}

#[test]
fn test_get_markup() {
    {
        let markup = "a&amp;b";
        let mo = INSTANCE.from_markup(markup);
        assert_eq!(markup, INSTANCE.markup_string(&mo));
    }

    {
        let safe = "abc";
        let mo = INSTANCE.from_plain_text_by_escaping(safe);
        assert_eq!(safe, INSTANCE.markup_string(&mo));
    }
    {
        let safe = "";
        let mo = INSTANCE.from_plain_text_by_escaping(safe);
        assert_eq!(safe, INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("<abc");
        assert_eq!("&lt;abc", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("abc>");
        assert_eq!("abc&gt;", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("<abc>");
        assert_eq!("&lt;abc&gt;", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("a&bc");
        assert_eq!("a&amp;bc", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("a&b&c");
        assert_eq!("a&amp;b&amp;c", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("a<&>b&c");
        assert_eq!("a&lt;&amp;&gt;b&amp;c", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("\"<a<&>b&c>\"");
        assert_eq!("&quot;&lt;a&lt;&amp;&gt;b&amp;c&gt;&quot;", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("<");
        assert_eq!("&lt;", INSTANCE.markup_string(&mo));
    }
    {
        let mo = INSTANCE.from_plain_text_by_escaping("'");
        let mc = INSTANCE.markup_string(&mo);
        assert_eq!("&#39;", mc);
        assert_eq!(Some(mc.clone()), mo.markup_content()); // cached
        assert_eq!(mc, INSTANCE.markup_string(&mo));
    }
}

fn mo(pc: Option<&str>, mc: Option<&str>) -> MarkupOutput {
    MarkupOutput::new(INSTANCE, pc.map(str::to_string), mc.map(str::to_string))
}

#[test]
fn test_concat() {
    assert_mo(Some("ab"), None, INSTANCE.concat(&mo(Some("a"), None), &mo(Some("b"), None)));
    assert_mo(None, Some("ab"), INSTANCE.concat(&mo(None, Some("a")), &mo(None, Some("b"))));
    assert_mo(None, Some("<a>&lt;b&gt;"), INSTANCE.concat(&mo(None, Some("<a>")), &mo(Some("<b>"), None)));
    assert_mo(None, Some("&lt;a&gt;<b>"), INSTANCE.concat(&mo(Some("<a>"), None), &mo(None, Some("<b>"))));
}

#[test]
fn test_escaple_plain_text() {
    assert_eq!("", INSTANCE.escape_plain_text(""));
    assert_eq!("a", INSTANCE.escape_plain_text("a"));
    assert_eq!("&lt;a&amp;b&#39;c&quot;d&gt;", INSTANCE.escape_plain_text("<a&b'c\"d>"));
    assert_eq!("a&amp;b", INSTANCE.escape_plain_text("a&b"));
    assert_eq!("&lt;&gt;", INSTANCE.escape_plain_text("<>"));
}

#[test]
fn test_is_empty() {
    assert!(INSTANCE.is_empty(&INSTANCE.from_markup("")));
    assert!(INSTANCE.is_empty(&INSTANCE.from_plain_text_by_escaping("")));
    assert!(!INSTANCE.is_empty(&INSTANCE.from_markup(" ")));
    assert!(!INSTANCE.is_empty(&INSTANCE.from_plain_text_by_escaping(" ")));
}

fn assert_mo(pc: Option<&str>, mc: Option<&str>, mo: MarkupOutput) {
    assert_eq!(pc.map(str::to_string), mo.plain_text_content());
    assert_eq!(mc.map(str::to_string), mo.markup_content());
}
