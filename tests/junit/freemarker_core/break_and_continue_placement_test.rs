//! `freemarker.core.BreakAndContinuePlacementTest` (`test/core/BreakAndContinuePlacementTest.java`): where
//! `#break` and `#continue` may stand, and the parse error elsewhere.
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! The inventory scoped `testInvalidPlacementMacroLoophole` to its incompatible_improvements 2.3.22 half; the
//! 2.3.23 half is a parse-time check that freemarker-rs's parser carries, so the method is ported whole.

use crate::template_test::{TemplateTest, V_2_3_22, V_2_3_23};

const BREAK_NESTING_ERROR_MESSAGE_PART: &str = "<#break> must be nested";
const CONTINUE_NESTING_ERROR_MESSAGE_PART: &str = "<#continue> must be nested";

#[test]
fn test_valid_placements() {
    let t = TemplateTest::default();
    t.assert_output("<#assign x = 1><#switch x><#case 1>one<#break><#case 2>two</#switch>", "one");
    t.assert_output("<#list 1..2 as x>${x}<#break></#list>", "1");
    t.assert_output("<#list 1..2 as x>${x}<#continue></#list>", "12");
    t.assert_output("<#list 1..2>[<#items as x>${x}<#break></#items>]</#list>", "[1]");
    t.assert_output("<#list 1..2 as x>${x}<#list 1..3>B<#break>E<#items as y></#items></#list>E</#list>.", "1B.");
    t.assert_output("<#list 1..2 as x>${x}<#list 3..4 as x>${x}<#break></#list>;</#list>", "13;23;");
    t.assert_output(
        "<#list [1..2, 3..4, [], 5..6] as xs>[<#list xs as x>${x}<#else><#break></#list>]</#list>.",
        "[12][34][.",
    );
    t.assert_output(
        concat!(
            "<#list [1..2, 3..4, [], 5..6] as xs>",
            "<#list xs>[<#items as x>${x}</#items>]<#else><#break></#list>",
            "</#list>."
        ),
        "[12][34].",
    );
    t.assert_output("<#forEach x in 1..2>${x}<#break></#forEach>", "1");
    t.assert_output("<#forEach x in 1..2>${x}<#continue></#forEach>", "12");
    t.assert_output("<#switch 1><#case 1>1<#break></#switch>", "1");
}

#[test]
fn test_invalid_placements() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#break>", &[BREAK_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains("<#continue>", &[CONTINUE_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains("<#switch 1><#case 1>1<#continue></#switch>", &[CONTINUE_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains("<#list 1..2 as x>${x}</#list><#break>", &[BREAK_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains("<#if false><#break></#if>", &[BREAK_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains("<#list xs><#break></#list>", &[BREAK_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains("<#list 1..2 as x>${x}<#else><#break></#list>", &[BREAK_NESTING_ERROR_MESSAGE_PART]);
}

#[test]
fn test_invalid_placement_macro_loophole() {
    let ftl = "<#list 1..2 as x>${x}<#macro m><#break></#macro></#list>";
    let mut t = TemplateTest::default();
    t.incompatible_improvements = V_2_3_22;
    t.assert_output(ftl, "12");
    t.incompatible_improvements = V_2_3_23;
    t.assert_error_contains(ftl, &[BREAK_NESTING_ERROR_MESSAGE_PART]);
    t.assert_error_contains(&ftl.replace("#break", "#continue"), &[CONTINUE_NESTING_ERROR_MESSAGE_PART]);
}
