//! `freemarker.core.CapturingAssignmentTest` (`test/core/CapturingAssignmentTest.java`): capturing `#assign`,
//! `#global` and `#local`, plain and under `outputFormat='HTML'`.
//!
//! Ported 4 of 4 upstream methods; 4 pass.
//! `createConfiguration()` adds a `StringTemplateLoader`, which [`TemplateTest`] always has.

use crate::template_test::TemplateTest;

#[test]
fn test_assign() {
    let t = TemplateTest::default();
    t.assert_output("<#assign x></#assign>[${x}]", "[]");
    t.assert_output("<#assign x><p>${1 + 1}</#assign>${x + '&'}", "<p>2&");
    t.assert_output("<#ftl outputFormat='HTML'><#assign x><p>${1 + 1}</#assign>${x + '&'}", "<p>2&amp;");
}

#[test]
fn test_assign_ns() {
    let mut t = TemplateTest::default();
    t.add_template("lib.ftl", "");
    t.assert_output(concat!("<#import 'lib.ftl' as lib>", "<#assign x in lib></#assign>[${lib.x}]"), "[]");
    t.assert_output(
        concat!("<#import 'lib.ftl' as lib>", "<#assign x in lib><p>${1 + 1}</#assign>${lib.x + '&'}"),
        "<p>2&",
    );
    t.assert_output(
        concat!(
            "<#ftl outputFormat='HTML'>",
            "<#import 'lib.ftl' as lib>",
            "<#assign x in lib><p>${1 + 1}</#assign>${lib.x + '&'}"
        ),
        "<p>2&amp;",
    );
}

#[test]
fn test_global() {
    let t = TemplateTest::default();
    t.assert_output("<#global x></#global>[${.globals.x}]", "[]");
    t.assert_output("<#global x><p>${1 + 1}</#global>${.globals.x + '&'}", "<p>2&");
    t.assert_output("<#ftl outputFormat='HTML'><#global x><p>${1 + 1}</#global>${.globals.x + '&'}", "<p>2&amp;");
}

#[test]
fn test_local() {
    let t = TemplateTest::default();
    t.assert_output("<#macro m><#local x></#local>[${x}]</#macro><@m/>${x!}", "[]");
    t.assert_output("<#macro m><#local x><p>${1 + 1}</#local>${x + '&'}</#macro><@m/>${x!}", "<p>2&");
    t.assert_output(
        concat!("<#ftl outputFormat='HTML'>", "<#macro m><#local x><p>${1 + 1}</#local>${x + '&'}</#macro><@m/>${x!}"),
        "<p>2&amp;",
    );
}
