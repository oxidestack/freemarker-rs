//! `freemarker.core.HeaderParsingTest` (`test/core/HeaderParsingTest.java`): whitespace around the `#ftl` header,
//! with and without whitespace stripping, at incompatible_improvements 2.3.21.
//!
//! Ported 1 of 1 upstream methods; 1 passes.
//! The inventory had the `setWhitespaceStripping(false)` half out (java-config); freemarker-rs parses with
//! `whitespace_stripping`, so both halves are ported. The `[#ftl]` permutations run under the default angle bracket
//! tag syntax, where a `[#ftl]` header switches the template to square brackets (`FTL.jj:884-888`).

use crate::template_test::{TemplateTest, V_2_3_21};

#[test]
fn test() {
    assert_output("<#ftl>text", "text", "text");
    assert_output(" <#ftl> text", " text", " text");
    assert_output("\n<#ftl>\ntext", "text", "text");
    assert_output("\n \n\n<#ftl> \ntext", "text", "text");
    assert_output("\n \n\n<#ftl>\n\ntext", "\ntext", "\ntext");
}

#[track_caller]
fn assert_output(ftl: &str, expected_out_stripped: &str, expected_out_non_stripped: &str) {
    for i in 0..4 {
        let mut ftl_permutation = ftl.to_string();
        if (i & 1) == 1 {
            ftl_permutation = ftl_permutation.replace("<#ftl>", "<#ftl encoding='utf-8'>");
        }
        if (i & 2) == 2 {
            ftl_permutation = ftl_permutation.replace('<', "[").replace('>', "]");
        }

        let mut t = TemplateTest::new(V_2_3_21);
        t.assert_output(&ftl_permutation, expected_out_stripped);
        t.whitespace_stripping = false;
        t.assert_output(&ftl_permutation, expected_out_non_stripped);
    }
}
