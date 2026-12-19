//! `freemarker.core.WhitespaceStrippingTest` (`test/core/WhitespaceStrippingTest.java`): white-space stripping of
//! directive-only lines, the `#ftl` header and comments, on and off, at incompatible_improvements 2.3.21.
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! The inventory had the non-stripped expectations out (`setWhitespaceStripping(false)`, java-config);
//! freemarker-rs parses with `whitespace_stripping`, so both halves are ported.

use crate::template_test::{TemplateTest, V_2_3_21};

#[test]
fn test_basics() {
    assert_output("<#assign x = 1>\n<#assign y = 2>\n${x}\n${y}", "1\n2", "\n\n1\n2");
    assert_output(" <#assign x = 1> \n <#assign y = 2> \n${x}\n${y}", "1\n2", "  \n  \n1\n2");
}

#[test]
fn test_ftl_header() {
    assert_output("<#ftl>x", "x", "x");
    assert_output("  <#ftl>  x", "  x", "  x");
    assert_output("\n<#ftl>\nx", "x", "x");
    assert_output("\n<#ftl>\t \nx", "x", "x");
    assert_output("  \n \n  <#ftl> \n \n  x", " \n  x", " \n  x");
}

#[test]
fn test_comment() {
    assert_output(" a <#-- --> b ", " a  b ", " a  b ");
    assert_output(" a \n<#-- -->\n b ", " a \n b ", " a \n\n b ");
    // These are wrong, but needed for 2.3.0 compatibility:
    assert_output(" a \n <#-- --> \n b ", " a \n  b ", " a \n  \n b ");
    assert_output(" a \n\t<#-- --> \n b ", " a \n\t b ", " a \n\t \n b ");
}

#[track_caller]
fn assert_output(ftl: &str, expected_out_stripped: &str, expected_out_non_stripped: &str) {
    let mut t = TemplateTest::new(V_2_3_21);
    t.assert_output(ftl, expected_out_stripped);

    t.whitespace_stripping = false;
    t.assert_output(ftl, expected_out_non_stripped);
}
