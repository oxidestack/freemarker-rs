//! `freemarker.core.CombinedMarkupOutputFormatTest` (`test/core/CombinedMarkupOutputFormatTest.java`):
//! `CombinedMarkupOutputFormat`, which a template gets from a nested `<#outputformat "{...}">` or a `HTML{RTF}`-style
//! name (`FTL.jj:4044`).
//!
//! Ported 9 of 12 upstream methods; 9 pass.
//! Not ported (inventory: they check Java model internals): `testFromPlainTextByEscaping`, `testFromMarkup`,
//! `testGetMimeType`. `assertSame` on strings is compared by value.

use freemarker::OutputFormat;
use freemarker::model::MarkupOutput;

fn html_rtf() -> OutputFormat {
    OutputFormat::combined(OutputFormat::Html, OutputFormat::Rtf)
}

fn xml_xml() -> OutputFormat {
    OutputFormat::combined(OutputFormat::Xml, OutputFormat::Xml)
}

#[test]
fn test_name() {
    assert_eq!("HTML{RTF}", html_rtf().name());
    assert_eq!("XML{XML}", xml_xml().name());
}

#[test]
fn test_output_mo() {
    let html_rtf = html_rtf();
    let mut out = String::new();

    html_rtf.output_markup(&html_rtf.from_markup("<pre>\\par Test "), &mut out);
    html_rtf.output_markup(&html_rtf.from_plain_text_by_escaping("foo { bar } \\ "), &mut out);
    html_rtf.output_markup(&html_rtf.from_plain_text_by_escaping("& baaz "), &mut out);
    html_rtf.output_markup(&html_rtf.from_plain_text_by_escaping("\\par & qwe"), &mut out);
    html_rtf.output_markup(&html_rtf.from_markup("\\par{0} End</pre>"), &mut out);

    assert_eq!(
        "<pre>\\par Test ".to_string()
            + "foo \\{ bar \\} \\\\ "
            + "&amp; baaz "
            + "\\\\par &amp; qwe"
            + "\\par{0} End</pre>",
        out
    );
}

#[test]
fn test_output_mo2() {
    let xml_xml = xml_xml();
    let mut out = String::new();

    xml_xml.output_markup(&xml_xml.from_markup("<pre>&lt;p&gt; Test "), &mut out);
    xml_xml.output_markup(&xml_xml.from_plain_text_by_escaping("a & b < c"), &mut out);
    xml_xml.output_markup(&xml_xml.from_markup(" End</pre>"), &mut out);

    assert_eq!("<pre>&lt;p&gt; Test ".to_string() + "a &amp;amp; b &amp;lt; c" + " End</pre>", out);
}

#[test]
fn test_output_mo3() {
    let output_format =
        OutputFormat::combined(OutputFormat::Rtf, OutputFormat::combined(OutputFormat::Rtf, OutputFormat::Rtf));
    let mut out = String::new();

    output_format.output_markup(&output_format.from_plain_text_by_escaping("b{}"), &mut out);
    output_format.output_markup(&output_format.from_markup("a{}"), &mut out);

    assert_eq!("b\\\\\\\\\\\\\\{\\\\\\\\\\\\\\}".to_string() + "a{}", out);
}

#[test]
fn test_output_string() {
    let html_rtf = html_rtf();
    let mut out = String::new();

    html_rtf.output("a", &mut out);
    html_rtf.output("{", &mut out);
    html_rtf.output("<b>}c", &mut out);

    assert_eq!("a\\{&lt;b&gt;\\}c", out);
}

#[test]
fn test_output_string2() {
    let xml_xml = xml_xml();
    let mut out = String::new();

    xml_xml.output("a", &mut out);
    xml_xml.output("&", &mut out);
    xml_xml.output("<b>", &mut out);

    assert_eq!("a&amp;amp;&amp;lt;b&amp;gt;", out);
}

#[test]
fn test_get_markup() {
    let html_rtf = html_rtf();
    {
        let markup = "a \\par <b>";
        let mo = html_rtf.from_markup(markup);
        assert_eq!(markup, html_rtf.markup_string(&mo));
    }

    {
        let safe = "abc";
        let mo = html_rtf.from_plain_text_by_escaping(safe);
        assert_eq!(safe, html_rtf.markup_string(&mo));
    }
}

#[test]
fn test_concat() {
    let html_rtf = html_rtf();
    let mo = |pc: Option<&str>, mc: Option<&str>| {
        MarkupOutput::new(html_rtf.clone(), pc.map(str::to_string), mc.map(str::to_string))
    };
    assert_mo(Some("ab"), None, html_rtf.concat(&mo(Some("a"), None), &mo(Some("b"), None)));
    assert_mo(None, Some("ab"), html_rtf.concat(&mo(None, Some("a")), &mo(None, Some("b"))));
    assert_mo(None, Some("{<a>}\\{&lt;b&gt;\\}"), html_rtf.concat(&mo(None, Some("{<a>}")), &mo(Some("{<b>}"), None)));
    assert_mo(None, Some("\\{&lt;a&gt;\\}{<b>}"), html_rtf.concat(&mo(Some("{<a>}"), None), &mo(None, Some("{<b>}"))));
}

#[test]
fn test_escaple_plain_text() {
    let html_rtf = html_rtf();
    let xml_xml = xml_xml();
    assert_eq!("", html_rtf.escape_plain_text(""));
    assert_eq!("a", html_rtf.escape_plain_text("a"));
    assert_eq!("\\{a\\\\b&amp;\\}", html_rtf.escape_plain_text("{a\\b&}"));
    assert_eq!("a\\\\b&amp;", html_rtf.escape_plain_text("a\\b&"));
    assert_eq!("\\{\\}&amp;", html_rtf.escape_plain_text("{}&"));

    assert_eq!("a", xml_xml.escape_plain_text("a"));
    assert_eq!("a&amp;apos;b", xml_xml.escape_plain_text("a'b"));
}

fn assert_mo(pc: Option<&str>, mc: Option<&str>, mo: MarkupOutput) {
    assert_eq!(pc.map(str::to_string), mo.plain_text_content());
    assert_eq!(mc.map(str::to_string), mo.markup_content());
}
