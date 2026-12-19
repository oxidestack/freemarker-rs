//! `freemarker.core.ParseTimeParameterBIErrorMessagesTest` (`test/core/ParseTimeParameterBIErrorMessagesTest.java`):
//! the parse-time parameter checks of `?then` and `?switch`, at incompatible_improvements 2.3.0.
//!
//! Ported 2 of 2 upstream methods; 2 pass.

use crate::template_test::TemplateTest;

#[test]
fn test_then() {
    let t = TemplateTest::default();
    t.assert_error_contains("${true?then}", &["expecting", "\"(\""]);
    t.assert_error_contains("${true?then + 1}", &["expecting", "\"(\""]);
    t.assert_error_contains("${true?then()}", &["?then", "2 parameters"]);
    t.assert_error_contains("${true?then(1)}", &["?then", "2 parameters"]);
    t.assert_output("${true?then(1, 2)}", "1");
    t.assert_error_contains("${true?then(1, 2, 3)}", &["?then", "2 parameters"]);
}

#[test]
fn test_switch() {
    let t = TemplateTest::default();
    t.assert_error_contains("${true?switch}", &["expecting", "\"(\""]);
    t.assert_error_contains("${true?switch + 1}", &["expecting", "\"(\""]);
    t.assert_error_contains("${true?switch()}", &["at least 2 parameters"]);
    t.assert_error_contains("${true?switch(true)}", &["at least 2 parameters"]);
    t.assert_output("${true?switch(true, 1)}", "1");
}
