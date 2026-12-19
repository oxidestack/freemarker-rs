//! `freemarker.core.CFormatTemplateTest` (`test/core/CFormatTemplateTest.java`): `<#setting c_format=...>` and what
//! each standard c format makes of a string with `?c`; a class name as the setting's value is refused.
//!
//! Ported 2 of 3 upstream methods; 2 pass. Left out: `testBooleanAndNullFormat`, which sets the test's own
//! `CustomCFormat` (a Java `CFormat` subclass) on the configuration; freemarker-rs's `c_format` is one of the standard
//! c formats, as a template can name no other (inventory §4, java-config).

use freemarker::beans::{JavaValue, wrap};

use crate::template_test::TemplateTest;

/// `@Before addDataModelVariables()`.
fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.add_to_data_model("s", wrap(JavaValue::String("a'b\"c\u{0001}".into())).unwrap().unwrap());
    t
}

#[test]
fn test_string_format() {
    let t = t();
    t.assert_output(
        concat!(
            "",
            "Default: ${s?c} ",
            "XS: <#setting c_format='XS'>${s?c} ",
            "JavaScript: <#setting c_format='JavaScript'>${s?c} ",
            "JSON: <#setting c_format='JSON'>${s?c} ",
            "Java: <#setting c_format='Java'>${s?c} "
        ),
        concat!(
            "",
            "Default: \"a'b\\\"c\\u0001\" ",
            "XS: a'b\"c\u{0001} ",
            "JavaScript: \"a'b\\\"c\\x01\" ",
            "JSON: \"a'b\\\"c\\u0001\" ",
            "Java: \"a'b\\\"c\\u0001\" "
        ),
    );
}

#[test]
fn test_unsafe_setting() {
    let t = t();
    t.assert_error_contains("<#setting c_format='com.example.ExploitCFormat()'>", &["not allowed"]);
    t.assert_error_contains("<#setting cFormat='com.example.ExploitCFormat()'>", &["not allowed"]);
}
