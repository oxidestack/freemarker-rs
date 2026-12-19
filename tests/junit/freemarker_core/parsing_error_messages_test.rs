//! `freemarker.core.ParsingErrorMessagesTest` (`test/core/ParsingErrorMessagesTest.java`): parse error messages
//! (needless interpolation, unknown and malformed directives, unclosed and mis-nested tags), in both tag syntaxes.
//!
//! Ported 6 of 6 upstream methods; 6 pass.
//! `createConfiguration()` sets incompatible_improvements 2.3.21 and `AUTO_DETECT_TAG_SYNTAX`; the methods that call
//! `setInterpolationSyntax` mid-test assign [`TemplateTest::interpolation_syntax`]. The inventory had only the angle
//! bracket half of `assertErrorContainsAS` and no `setInterpolationSyntax` part in scope (java-config); freemarker-rs
//! parses with those settings, so every assertion is ported.

use freemarker::lexer::InterpolationSyntax;
use freemarker::parser::TagSyntax;

use crate::template_test::{CaughtError, TemplateTest, V_2_3_21};

fn t() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_21);
    t.tag_syntax = TagSyntax::AutoDetect;
    t
}

/// `assertErrorContains` with both angle bracket and square bracket tag syntax, by converting the input tag syntax
/// (a primitive search-and-replace, as upstream's).
#[track_caller]
fn assert_error_contains_as(t: &TemplateTest, angle_brackets_ftl: &str, expected_substrings: &[&str]) -> CaughtError {
    t.assert_error_contains(angle_brackets_ftl, expected_substrings);
    let square = angle_brackets_ftl.replace('<', "[").replace('>', "]");
    t.assert_error_contains(&square, expected_substrings)
}

#[test]
fn test_needless_interpolation() {
    let mut t = t();
    assert_error_contains_as(&t, "<#if ${x} == 3></#if>", &["instead of ${"]);
    assert_error_contains_as(&t, "<#if ${x == 3}></#if>", &["instead of ${"]);
    assert_error_contains_as(&t, "<@foo ${x == 3} />", &["instead of ${"]);
    t.interpolation_syntax = InterpolationSyntax::SquareBracket;
    assert_error_contains_as(&t, "<@foo [= x == 3] />", &["instead of [="]);
}

#[test]
fn test_wrong_directive_names() {
    let t = t();
    assert_error_contains_as(&t, "<#foo />", &["nknown directive", "#foo"]);
    assert_error_contains_as(&t, "<#set x = 1 />", &["nknown directive", "#set", "#assign"]);
    assert_error_contains_as(&t, "<#iterator></#iterator>", &["nknown directive", "#iterator", "#list"]);
}

#[test]
fn test_bug402() {
    let t = t();
    assert_error_contains_as(&t, "<#list 1..i as k>${k}<#list>", &["existing directive", "malformed", "#list"]);
    assert_error_contains_as(&t, "<#assign>", &["existing directive", "malformed", "#assign"]);
    assert_error_contains_as(&t, "</#if x>", &["existing directive", "malformed", "#if"]);
    assert_error_contains_as(&t, "<#compress x>", &["existing directive", "malformed", "#compress"]);
}

#[test]
fn test_unclosed_directives() {
    let t = t();
    assert_error_contains_as(&t, "<#macro x>", &["#macro", "unclosed"]);
    assert_error_contains_as(&t, "<#macro x></#function>", &["macro end tag"]);
    assert_error_contains_as(&t, "<#function x>", &["#macro", "unclosed"]);
    assert_error_contains_as(&t, "<#function x></#macro>", &["function end tag"]);
    assert_error_contains_as(&t, "<#assign x>", &["#assign", "unclosed"]);
    assert_error_contains_as(&t, "<#macro m><#local x>", &["#local", "unclosed"]);
    assert_error_contains_as(&t, "<#global x>", &["#global", "unclosed"]);
    assert_error_contains_as(&t, "<@foo>", &["@...", "unclosed"]);
    assert_error_contains_as(&t, "<#list xs as x>", &["#list", "unclosed"]);
    assert_error_contains_as(&t, "<#list xs as x><#if x>", &["#if", "unclosed"]);
    assert_error_contains_as(&t, "<#list xs as x><#if x><#if q><#else>", &["#if", "unclosed"]);
    assert_error_contains_as(&t, "<#list xs as x><#if x><#if q><#else><#macro x>qwe", &["#macro", "unclosed"]);
    assert_error_contains_as(&t, "${(blah", &["\"(\"", "unclosed"]);
    assert_error_contains_as(&t, "${blah", &["\"{\"", "unclosed"]);
}

#[test]
fn test_interpolating_closings_errors() {
    let mut t = t();
    assert_error_contains_as(&t, "<#ftl>${x", &["unclosed"]);
    assert_error_contains_as(&t, "<#assign x = x}>", &["\"}\"", "open"]);
    t.assert_output("<#assign x = '${x'>", ""); // Legacy glitch... should fail in theory.

    for syntax in [InterpolationSyntax::Legacy, InterpolationSyntax::Dollar] {
        t.interpolation_syntax = syntax;
        assert_error_contains_as(&t, "<#ftl>${'x']", &["\"]\"", "open"]);
        t.assert_error_contains("<#ftl>${'x'>", &["end of file"]);
        t.assert_error_contains("[#ftl]${'x'>", &["end of file"]);
    }
}

#[test]
fn test_nesting_errors() {
    let t = t();
    t.assert_error_contains("<#if true><#list xs as x></list></#if>", &["</#if>", "#list", "end-tag"]);
    t.assert_error_contains("<#if true><#assign x><#else></#assign></#if>", &["<#else>", "#if", "#list", "#assign"]);
    t.assert_error_contains("<#list xs><#items as x></#list>", &["</#list>", "#items", "end-tag"]);
    t.assert_error_contains("<#list xs as x><#sep></#if></#list>", &["</#if>", "#list", "#sep", "end-tag"]);
    t.assert_error_contains("<#list xs as x>", &["end of file", "#list", "end-tag"]);
    t.assert_error_contains("<#if true>text<#list xs as x></#list>", &["end of file", "#if", "end-tag"]);
}
