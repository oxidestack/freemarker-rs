//! `freemarker.core.UnclosedCommentTest` (`test/core/UnclosedCommentTest.java`): an unclosed `<#--` or `#noparse`
//! at the end of the template, before (2.3.20) and after (2.3.21) the incompatible_improvements fix.
//!
//! Ported 2 of 2 upstream methods; 2 pass.
//! The inventory had `testFixedBehavior` out (ici 2.3.21); freemarker-rs parses with `incompatible_improvements`,
//! so it is ported too.

use crate::template_test::{TemplateTest, V_2_3_21};

const UNCLOSED_COMMENT_0: &str = "foo<#--";
const UNCLOSED_COMMENT_1: &str = "foo<#-- ";
const UNCLOSED_COMMENT_2: &str = "foo<#--bar";
const UNCLOSED_COMMENT_3: &str = "foo\n<#--\n";

const UNCLOSED_NOPARSE_0: &str = "foo<#noparse>";
const UNCLOSED_NOPARSE_1: &str = "foo<#noparse> ";
const UNCLOSED_NOPARSE_2: &str = "foo<#noparse>bar";
const UNCLOSED_NOPARSE_3: &str = "foo\n<#noparse>\n";

/// `Configuration.VERSION_2_3_20`.
const V_2_3_20: u32 = 2_003_020;

#[test]
fn test_legacy_behavior() {
    let t = TemplateTest::new(V_2_3_20);
    t.assert_error_contains(UNCLOSED_COMMENT_0, &["end of file"]);
    t.assert_output(UNCLOSED_COMMENT_1, "foo");
    t.assert_output(UNCLOSED_COMMENT_2, "foo");
    t.assert_output(UNCLOSED_COMMENT_3, "foo\n");
    t.assert_error_contains(UNCLOSED_NOPARSE_0, &["end of file"]);
    t.assert_output(UNCLOSED_NOPARSE_1, "foo");
    t.assert_output(UNCLOSED_NOPARSE_2, "foo");
    t.assert_output(UNCLOSED_NOPARSE_3, "foo\n");
}

#[test]
fn test_fixed_behavior() {
    let t = TemplateTest::new(V_2_3_21);
    t.assert_error_contains(UNCLOSED_COMMENT_0, &["end of file"]); // Not too good...
    t.assert_error_contains(UNCLOSED_COMMENT_1, &["Unclosed", "<#--"]);
    t.assert_error_contains(UNCLOSED_COMMENT_2, &["Unclosed", "<#--"]);
    t.assert_error_contains(UNCLOSED_COMMENT_3, &["Unclosed", "<#--"]);
    t.assert_error_contains(UNCLOSED_NOPARSE_0, &["end of file"]); // Not too good...
    t.assert_error_contains(UNCLOSED_NOPARSE_1, &["Unclosed", "#noparse"]);
    t.assert_error_contains(UNCLOSED_NOPARSE_2, &["Unclosed", "#noparse"]);
    t.assert_error_contains(UNCLOSED_NOPARSE_3, &["Unclosed", "#noparse"]);
}
