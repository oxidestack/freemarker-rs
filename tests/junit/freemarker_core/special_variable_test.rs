//! `freemarker.core.SpecialVariableTest` (`test/core/SpecialVariableTest.java`): the special variable names are
//! sorted, `.version`, `.incompatible_improvements` and `.auto_esc` under each auto-escaping policy and output format.
//!
//! Ported 4 of 4 upstream methods; 4 pass.

use freemarker::ast::{AutoEscapingPolicy, OutputFormat};

use crate::template_test::{TemplateTest, V_2_3_23};

#[test]
fn test_names_sorted() {
    let mut prev_name: Option<&str> = None;
    for name in freemarker::builtins::SPEC_VAR_NAMES {
        if let Some(prev) = prev_name {
            // `String.compareTo` (UTF-16 order; the names are ASCII).
            assert!(name > prev, "{name:?} > {prev:?}");
        }
        prev_name = Some(name);
    }
}

#[test]
fn test_version() {
    let t = TemplateTest::default();
    // `Configuration.getVersion().toString()`: the 2.3.32 release freemarker-rs ports (`version.properties`).
    let version_str = "2.3.32";
    t.assert_output("${.version}", version_str);
}

/// `Version.toString()` of `getIncompatibleImprovements()`.
fn version_string(v: u32) -> String {
    format!("{}.{}.{}", v / 1_000_000, v / 1000 % 1000, v % 1000)
}

#[test]
fn test_incompation_improvements() {
    let mut t = TemplateTest::default();
    t.assert_output("${.incompatibleImprovements}", &version_string(t.incompatible_improvements));

    t.incompatible_improvements = V_2_3_23;
    t.assert_output("${.incompatible_improvements}", &version_string(t.incompatible_improvements));
}

#[test]
fn test_auto_esc() {
    let mut t = TemplateTest::default();

    for auto_escaping in [AutoEscapingPolicy::EnableIfDefault, AutoEscapingPolicy::EnableIfSupported] {
        t.auto_escaping_policy = auto_escaping;
        t.output_format = OutputFormat::Html;
        t.assert_output("${.autoEsc?c}", "true");
        t.assert_output("<#ftl autoEsc=false>${.autoEsc?c}", "false");
        t.output_format = OutputFormat::PlainText;
        t.assert_output("${.autoEsc?c}", "false");
        t.output_format = OutputFormat::Undefined;
        t.assert_output("${.autoEsc?c}", "false");
    }

    t.auto_escaping_policy = AutoEscapingPolicy::Disable;
    t.output_format = OutputFormat::Html;
    t.assert_output("${.autoEsc?c}", "false");
    t.assert_output("<#ftl autoEsc=true>${.autoEsc?c}", "true");
    t.output_format = OutputFormat::PlainText;
    t.assert_output("${.autoEsc?c}", "false");
    t.output_format = OutputFormat::Undefined;
    t.assert_output("${.autoEsc?c}", "false");

    t.auto_escaping_policy = AutoEscapingPolicy::EnableIfDefault;
    t.assert_output(
        concat!(
            "${.autoEsc?c} ",
            "<#outputFormat 'HTML'>${.autoEsc?c}</#outputFormat> ",
            "<#outputFormat 'undefined'>${.autoEsc?c}</#outputFormat> ",
            "<#outputFormat 'HTML'>",
            "${.autoEsc?c} <#noAutoEsc>${.autoEsc?c} ",
            "<#autoEsc>${.autoEsc?c}</#autoEsc> ${.autoEsc?c}</#noAutoEsc> ${.autoEsc?c}",
            "</#outputFormat>"
        ),
        concat!("false true false ", "true false true false true"),
    );

    t.assert_error_contains("${.autoEscaping}", &["You may meant: \"autoEsc\""]);
}
