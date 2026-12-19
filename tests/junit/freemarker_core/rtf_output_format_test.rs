//! `freemarker.core.RTFOutputFormatTest` (`test/core/RTFOutputFormatTest.java`): `RTFOutputFormat`, which a
//! template selects with `<#outputformat "RTF">` or `<#ftl output_format="RTF">`.
//!
//! Ported 5 of 8 upstream methods; 5 pass.
//! Not ported (inventory: they check Java model internals, as in `HTMLOutputFormatTest`): `testFromPlainTextByEscaping`,
//! `testFromMarkup`, `testGetMimeType`. `assertSame` on strings is compared by value.

use freemarker::OutputFormat;
use freemarker::model::MarkupOutput;

const INSTANCE: OutputFormat = OutputFormat::Rtf;

#[test]
fn test_output_mo() {
    let mut out = String::new();

    INSTANCE.output_markup(&INSTANCE.from_markup("\\par Test "), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("foo { bar } \\ "), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("baaz "), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("\\par qweqwe"), &mut out);
    INSTANCE.output_markup(&INSTANCE.from_markup("\\par{0} End"), &mut out);

    assert_eq!("\\par Test ".to_string() + "foo \\{ bar \\} \\\\ " + "baaz " + "\\\\par qweqwe" + "\\par{0} End", out);
}

#[test]
fn test_output_string() {
    let mut out = String::new();

    INSTANCE.output("a", &mut out);
    INSTANCE.output("{", &mut out);
    INSTANCE.output("b}c", &mut out);

    assert_eq!("a\\{b\\}c", out);
}

#[test]
fn test_get_markup() {
    {
        let markup = "a \\par b";
        let mo = INSTANCE.from_markup(markup);
        assert_eq!(markup, INSTANCE.markup_string(&mo));
    }

    {
        let safe = "abc";
        let mo = INSTANCE.from_plain_text_by_escaping(safe);
        assert_eq!(safe, INSTANCE.markup_string(&mo));
    }
}

fn mo(pc: Option<&str>, mc: Option<&str>) -> MarkupOutput {
    MarkupOutput::new(INSTANCE, pc.map(str::to_string), mc.map(str::to_string))
}

#[test]
fn test_concat() {
    assert_mo(Some("ab"), None, INSTANCE.concat(&mo(Some("a"), None), &mo(Some("b"), None)));
    assert_mo(None, Some("ab"), INSTANCE.concat(&mo(None, Some("a")), &mo(None, Some("b"))));
    assert_mo(None, Some("{a}\\{b\\}"), INSTANCE.concat(&mo(None, Some("{a}")), &mo(Some("{b}"), None)));
    assert_mo(None, Some("\\{a\\}{b}"), INSTANCE.concat(&mo(Some("{a}"), None), &mo(None, Some("{b}"))));
}

#[test]
fn test_escaple_plain_text() {
    assert_eq!("", INSTANCE.escape_plain_text(""));
    assert_eq!("a", INSTANCE.escape_plain_text("a"));
    assert_eq!("\\{a\\\\b\\}", INSTANCE.escape_plain_text("{a\\b}"));
    assert_eq!("a\\\\b", INSTANCE.escape_plain_text("a\\b"));
    assert_eq!("\\{\\}", INSTANCE.escape_plain_text("{}"));
}

fn assert_mo(pc: Option<&str>, mc: Option<&str>, mo: MarkupOutput) {
    assert_eq!(pc.map(str::to_string), mo.plain_text_content());
    assert_eq!(mc.map(str::to_string), mo.markup_content());
}
