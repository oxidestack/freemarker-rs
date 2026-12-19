//! `freemarker.core.InterpretSettingInheritanceTest` (`test/core/InterpretSettingInheritanceTest.java`): which
//! `tag_syntax` and `strip_whitespace` a template made with `?interpret` (or `?eval` then `?interpret`) gets from
//! the configuration and from its own and its caller's `#ftl` header.
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! The inventory had the SQUARE_BRACKET/AUTO_DETECT tag syntax and `setWhitespaceStripping(false)` blocks out
//! (java-config); freemarker-rs parses with `tag_syntax` and `whitespace_stripping`, so every block is ported.

use freemarker::parser::TagSyntax;

use crate::template_test::TemplateTest;

const FTL_A_S_A: &str = "<#ftl><@'[#if true]s[/#if]<#if true>a</#if>'?interpret />";
const FTL_A_A_S: &str = "<#ftl><@'<#if true>a</#if>[#if true]s[/#if]'?interpret />";
const FTL_S_S_A: &str = "[#ftl][@'[#if true]s[/#if]<#if true>a</#if>'?interpret /]";
const FTL_S_A_S: &str = "[#ftl][@'<#if true>a</#if>[#if true]s[/#if]'?interpret /]";
const OUT_S_A_WHEN_SYNTAX_IS_S: &str = "s<#if true>a</#if>";
const OUT_S_A_WHEN_SYNTAX_IS_A: &str = "[#if true]s[/#if]a";
const OUT_A_S_WHEN_SYNTAX_IS_A: &str = "a[#if true]s[/#if]";
const OUT_A_S_WHEN_SYNTAX_IS_S: &str = "<#if true>a</#if>s";

#[test]
fn tag_syntax_test() {
    let mut t = TemplateTest::default();

    t.tag_syntax = TagSyntax::AngleBracket;
    t.assert_output(FTL_S_A_S, OUT_A_S_WHEN_SYNTAX_IS_A);
    t.assert_output(FTL_S_S_A, OUT_S_A_WHEN_SYNTAX_IS_A);
    t.assert_output(FTL_A_A_S, OUT_A_S_WHEN_SYNTAX_IS_A);
    t.assert_output(FTL_A_S_A, OUT_S_A_WHEN_SYNTAX_IS_A);

    t.tag_syntax = TagSyntax::SquareBracket;
    t.assert_output(FTL_S_A_S, OUT_A_S_WHEN_SYNTAX_IS_S);
    t.assert_output(FTL_S_S_A, OUT_S_A_WHEN_SYNTAX_IS_S);
    t.assert_output(FTL_A_A_S, OUT_A_S_WHEN_SYNTAX_IS_S);
    t.assert_output(FTL_A_S_A, OUT_S_A_WHEN_SYNTAX_IS_S);

    t.tag_syntax = TagSyntax::AutoDetect;
    t.assert_output(FTL_S_A_S, OUT_A_S_WHEN_SYNTAX_IS_A);
    t.assert_output(FTL_S_S_A, OUT_S_A_WHEN_SYNTAX_IS_S);
    t.assert_output(FTL_A_A_S, OUT_A_S_WHEN_SYNTAX_IS_A);
    t.assert_output(FTL_A_S_A, OUT_S_A_WHEN_SYNTAX_IS_S);
    t.assert_output("<@'[#ftl]x'?interpret />[#if true]y[/#if]", "x[#if true]y[/#if]");
}

#[test]
fn whitespace_stripping_test() {
    let mut t = TemplateTest::default();

    t.whitespace_stripping = true;
    t.assert_output("<#assign x = 1>\nX<@'<#assign x = 1>\\nY'?interpret />", "XY");
    t.assert_output("<#ftl stripWhitespace=false><#assign x = 1>\nX<@'<#assign x = 1>\\nY'?interpret />", "\nXY");
    t.assert_output("<#assign x = 1>\nX<@'<#ftl stripWhitespace=false><#assign x = 1>\\nY'?interpret />", "X\nY");

    t.whitespace_stripping = false;
    t.assert_output("<#assign x = 1>\nX<@'<#assign x = 1>\\nY'?interpret />", "\nX\nY");
    t.assert_output("<#ftl stripWhitespace=true><#assign x = 1>\nX<@'<#assign x = 1>\\nY'?interpret />", "X\nY");
    t.assert_output("<#assign x = 1>\nX<@'<#ftl stripWhitespace=true><#assign x = 1>\\nY'?interpret />", "\nXY");
}

#[test]
fn eval_test() {
    let mut t = TemplateTest::default();

    t.tag_syntax = TagSyntax::AngleBracket;
    t.assert_output("<@'\"[#if true]s[/#if]<#if true>a</#if>\"?interpret'?eval />", OUT_S_A_WHEN_SYNTAX_IS_A);
    t.assert_output("[#ftl][@'\"[#if true]s[/#if]<#if true>a</#if>\"?interpret'?eval /]", OUT_S_A_WHEN_SYNTAX_IS_A);

    t.tag_syntax = TagSyntax::SquareBracket;
    t.assert_output("[@'\"[#if true]s[/#if]<#if true>a</#if>\"?interpret'?eval /]", OUT_S_A_WHEN_SYNTAX_IS_S);
    t.assert_output("<#ftl><@'\"[#if true]s[/#if]<#if true>a</#if>\"?interpret'?eval />", OUT_S_A_WHEN_SYNTAX_IS_S);
}
