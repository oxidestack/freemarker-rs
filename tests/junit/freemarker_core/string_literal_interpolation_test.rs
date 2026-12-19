//! `freemarker.core.StringLiteralInterpolationTest` (`test/core/StringLiteralInterpolationTest.java`):
//! `${...}` and `#{...}` inside string literals, the legacy escaping and length glitches, errors, `#escape`, and the
//! incompatible_improvements inheritance of `?interpret`-less nested parsing (fixed in 2.3.24).
//!
//! Ported 6 of 7 upstream methods; 6 pass.
//! Not ported:
//! - `markup`: needs `setCustomNumberFormats` with the test's Java `PrintfGTemplateNumberFormatFactory` (`@G`),
//!   java-config; freemarker-rs has no custom number formats (Keycloak registers none).
//!
//! The inventory had the 2.3.24 half of `iciInheritanceBugFixed` out; freemarker-rs parses with
//! `incompatible_improvements`, so both halves are ported.

use freemarker::model::SimpleNumber;

use crate::template_test::{TemplateTest, V_2_3_23, V_2_3_24};

fn with_x() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.add_to_data_model("x", SimpleNumber::model(1));
    t
}

#[test]
fn basics() {
    let t = with_x();
    t.assert_output("${'${x}'}", "1");
    t.assert_output("${'#{x}'}", "1");
    t.assert_output("${'a${x}b${x*2}c'}", "a1b2c");
    t.assert_output("${'a#{x}b#{x*2}c'}", "a1b2c");
    t.assert_output("${'a#{x; m2}'}", "a1.00");
    t.assert_output("${'${x} ${x}'}", "1 1");
    t.assert_output("${'$\\{x}'}", "${x}");
    t.assert_output("${'$\\{x} $\\{x}'}", "${x} ${x}");
    t.assert_output("${'<#-- not a comment -->${x}'}", "<#-- not a comment -->1");
    t.assert_output("${'<#-- not a comment -->$\\{x}'}", "<#-- not a comment -->${x}");
    t.assert_output("${'<#assign x = 2> ${x} <#assign x = 2>'}", "<#assign x = 2> 1 <#assign x = 2>");
    t.assert_output("${'<#assign x = 2> $\\{x} <#assign x = 2>'}", "<#assign x = 2> ${x} <#assign x = 2>");
    t.assert_output("${'<@x/>${x}<@x/>'}", "<@x/>1<@x/>");
    t.assert_output("${'<@x/>$\\{x}<@x/>'}", "<@x/>${x}<@x/>");
    t.assert_output("${'<@ ${x}<@'}", "<@ 1<@");
    t.assert_output("${'<@ $\\{x}<@'}", "<@ ${x}<@");
    t.assert_output("${'</@x>${x}'}", "</@x>1");
    t.assert_output("${'</@x>$\\{x}'}", "</@x>${x}");
    t.assert_output("${'</@ ${x}</@'}", "</@ 1</@");
    t.assert_output("${'</@ $\\{x}</@'}", "</@ ${x}</@");
    t.assert_output("${'[@ ${x}'}", "[@ 1");
    t.assert_output("${'[@ $\\{x}'}", "[@ ${x}");
}

/// Broken behavior for backward compatibility.
#[test]
fn legacy_escaping_bug_still_present() {
    let t = with_x();
    t.assert_output("${'$\\{x} ${x}'}", "1 1");
    t.assert_output("${'${x} $\\{x}'}", "1 1");
}

#[test]
fn legacy_length_glitch() {
    let t = TemplateTest::default();
    t.assert_output("${'${'}", "${");
    t.assert_output("${'${1'}", "${1");
    t.assert_output("${'${}'}", "${}");
    t.assert_output("${'${1}'}", "1");
    t.assert_error_contains("${'${  '}", &[""]);
}

#[test]
fn test_errors() {
    let t = with_x();
    t.assert_error_contains_class("${'${noSuchVar}'}", "InvalidReferenceException", &["missing", "noSuchVar"]);
    t.assert_error_contains("${'${x/0}'}", &["zero"]);
}

#[test]
fn escaping() {
    let t = TemplateTest::default();
    t.assert_output("<#escape x as x?html><#assign x = '&'>${x} ${'${x}'}</#escape> ${x}", "&amp; &amp; &");
}

#[test]
fn ici_inheritance_bug_fixed() {
    let mut t = TemplateTest::default();
    // Broken behavior emulated:
    t.incompatible_improvements = V_2_3_23;
    t.assert_output("${'&\\''?html} ${\"${'&\\\\\\''?html}\"}", "&amp;&#39; &amp;'");

    // Fix enabled:
    t.incompatible_improvements = V_2_3_24;
    t.assert_output("${'&\\''?html} ${\"${'&\\\\\\''?html}\"}", "&amp;&#39; &amp;&#39;");
}
