//! `freemarker.core.CallerTemplateNameTest` (`test/core/CallerTemplateNameTest.java`): `.caller_template_name`
//! across `#include`, `#import`, nested content, arguments and localized lookup.
//!
//! Ported 10 of 10 upstream methods; 10 pass.
//! The class runs at incompatible_improvements 2.3.28.

use crate::template_test::{TemplateTest, V_2_3_27, V_2_3_28};

/// `createConfiguration()`.
fn template_test() -> TemplateTest {
    TemplateTest::new(V_2_3_28)
}

#[test]
fn test_baics() {
    let mut t = template_test();
    t.add_template(
        "main.ftl",
        concat!(
            "",
            "<#macro m>${.callerTemplateName}</#macro>",
            "<#function f()><#return .callerTemplateName></#function>",
            "<@m /> ${f()} [<#include 'other.ftl'>] <@m /> ${f()}"
        ),
    );
    t.add_template("other.ftl", concat!("", "<@m /> ${f()} [<#include 'yet-another.ftl'>] <@m /> ${f()}"));
    t.add_template("yet-another.ftl", concat!("", "<@m /> ${f()}"));

    t.assert_output_for_named(
        "main.ftl",
        concat!(
            "",
            "main.ftl main.ftl ",
            "[other.ftl other.ftl ",
            "[yet-another.ftl yet-another.ftl] ",
            "other.ftl other.ftl] ",
            "main.ftl main.ftl"
        ),
    );
}

#[test]
fn test_no_caller() {
    let mut t = template_test();
    t.assert_error_contains("${.callerTemplateName}", &["no macro or function", ".callerTemplateName"]);
    t.assert_error_contains("${.caller_template_name}", &["no macro or function", ".caller_template_name"]);

    t.assert_error_contains(
        concat!("", "<#macro m><#nested></#macro>", "<@m>${.callerTemplateName}</@>"),
        &["no macro or function", ".callerTemplateName"],
    );

    t.add_template("main.ftl", "${.callerTemplateName}");
    t.assert_error_contains_for_named("main.ftl", &["no macro or function"]);
}

#[test]
fn test_nameless_caller() {
    let t = template_test();
    t.assert_output(concat!("", "<#macro m2>${.callerTemplateName}</#macro>", "[<@m2/>]"), "[]");
}

#[test]
fn test_nested() {
    let mut t = template_test();
    t.add_template("main.ftl", concat!("", "<#include 'lib1.ftl'>", "<#include 'lib2.ftl'>", "<@m1 />"));
    t.add_template(
        "lib1.ftl",
        concat!(
            "",
            "<#macro m1>",
            "${.callerTemplateName} [<@m2>${.callerTemplateName}</@m2>] ${.callerTemplateName}",
            "</#macro>"
        ),
    );
    t.add_template(
        "lib2.ftl",
        concat!("", "<#macro m2>", "${.callerTemplateName} [<#nested>] ${.callerTemplateName}", "</#macro>"),
    );
    t.assert_output_for_named("main.ftl", concat!("", "main.ftl [lib1.ftl [main.ftl] lib1.ftl] main.ftl"));
}

#[test]
fn test_self_caller() {
    let mut t = template_test();
    t.add_template("main.ftl", concat!("", "<#macro m>${.callerTemplateName}</#macro>", "<@m />"));
    t.assert_output_for_named("main.ftl", "main.ftl");
}

#[test]
fn test_imported_template_caller() {
    let mut t = template_test();
    t.add_template("main.ftl", concat!("", "<#import 'lib/foo.ftl' as foo>", "<@foo.m />, <@foo.m2 />"));
    t.add_template(
        "lib/foo.ftl",
        concat!(
            "",
            "<#macro m>${.callerTemplateName}</#macro>",
            "<#macro m2><@m3/></#macro>",
            "<#macro m3>${.callerTemplateName}</#macro>"
        ),
    );
    t.assert_output_for_named("main.ftl", "main.ftl, lib/foo.ftl");
}

#[test]
fn test_nested_into_non_user_directives() {
    let mut t = template_test();
    t.add_template(
        "main.ftl",
        concat!("", "<#macro m><#list 1..2 as _><#if true>${.callerTemplateName}</#if>;</#list></#macro>", "<@m/>"),
    );
    t.assert_output_for_named("main.ftl", "main.ftl;main.ftl;");
}

#[test]
fn test_used_in_argument() {
    let mut t = template_test();
    t.add_template(
        "main.ftl",
        concat!(
            "",
            "<#include 'inc.ftl'>",
            "<#macro start>",
            "<@m .callerTemplateName />",
            "<@m2 />",
            "</#macro>",
            "<@start />"
        ),
    );
    t.add_template(
        "inc.ftl",
        concat!(
            "",
            "<#macro m x y=.callerTemplateName>",
            "x: ${x}; y: ${y}; caller: ${.callerTemplateName};",
            "</#macro>",
            "<#macro m2><@m .callerTemplateName /></#macro>"
        ),
    );

    for _ in 0..2 {
        t.assert_output_for_named(
            "main.ftl",
            concat!("", "x: main.ftl; y: main.ftl; caller: main.ftl;", "x: main.ftl; y: inc.ftl; caller: inc.ftl;"),
        );
        t.incompatible_improvements = V_2_3_27; // Has no effect
    }
}

#[test]
fn test_returns_lookup_name() {
    let mut t = template_test();
    t.add_template("main_en.ftl", concat!("", "<#macro m>${.callerTemplateName}</#macro>", "<@m />"));
    t.assert_output_for_named("main.ftl", "main.ftl"); // Not main_en.ftl
}

#[test]
fn test_legacy_call() {
    let mut t = template_test();
    t.add_template("main_en.ftl", concat!("", "<#macro m>${.callerTemplateName}</#macro>", "<#call m>"));
    t.assert_output_for_named("main.ftl", "main.ftl"); // Not main_en.ftl
}
