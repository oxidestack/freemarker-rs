//! `freemarker.core.XMLOutputFormatTest` (`test/core/XMLOutputFormatTest.java`): `XMLOutputFormat`, which a
//! template selects with `<#outputformat "XML">`.
//!
//! Ported 3 of 4 upstream methods; 3 pass.
//! Not ported (inventory: Java-only): `testGetMimeType`.

use freemarker::OutputFormat;

const INSTANCE: OutputFormat = OutputFormat::Xml;

#[test]
fn test_output_mo() {
    let mut out = String::new();
    INSTANCE.output_markup(&INSTANCE.from_plain_text_by_escaping("a'b"), &mut out);
    assert_eq!("a&apos;b", out);
}

#[test]
fn test_output_string() {
    let mut out = String::new();
    INSTANCE.output("a'b", &mut out);
    assert_eq!("a&apos;b", out);
}

#[test]
fn test_escaple_plain_text() {
    assert_eq!("", INSTANCE.escape_plain_text(""));
    assert_eq!("a", INSTANCE.escape_plain_text("a"));
    assert_eq!("&lt;a&amp;b&apos;c&quot;d&gt;", INSTANCE.escape_plain_text("<a&b'c\"d>"));
    assert_eq!("&lt;&gt;", INSTANCE.escape_plain_text("<>"));
}
