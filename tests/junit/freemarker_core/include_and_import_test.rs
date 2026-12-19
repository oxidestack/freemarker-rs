//! `freemarker.core.IncludeAndImportTest` (`test/core/IncludeAndImportTest.java`): `#include` and `#import` run
//! counts, the global variable an import in the main namespace creates, auto-includes and auto-imports, and
//! namespace identity under localized lookup.
//!
//! Ported 6 of 12 upstream methods; 6 pass.
//! The inventory scoped the class to 5 methods and to the incompatible_improvements 2.3.0 assertion of
//! `importInMainCreatesGlobalBugfix`; freemarker-rs now has `auto_include`/`auto_import` and the 2.3.24 import
//! bugfix, so `autoIncludeAndAutoImport` and both halves of the bugfix method are ported.
//! Not ported (inventory §4): `lazyImportBasics`, `lazyImportAndLocale`, `lazyAutoImportSettings`,
//! `lazyAutoImportMixedWithManualImport` and `lazyImportErrors` (java-config: `lazy_imports`/`lazy_auto_imports`,
//! which freemarker-rs does not carry), `lazilyInitializingNamespaceOverridesAll` (Java reflection over
//! `Environment.LazilyInitializedNamespace`).

use crate::template_test::{TemplateTest, V_2_3_24};

/// `createConfiguration()` and `setup()`.
fn template_test() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.add_template("inc1.ftl", "[inc1]<#global inc1Cnt = (inc1Cnt!0) + 1><#global history = (history!) + 'I'>");
    t.add_template("inc2.ftl", "[inc2]");
    t.add_template("inc3.ftl", "[inc3]");
    t.add_template(
        "lib1.ftl",
        concat!(
            "<#global lib1Cnt = (lib1Cnt!0) + 1><#global history = (history!) + 'L1'>",
            "<#macro m>In lib1</#macro>"
        ),
    );
    t.add_template("lib2.ftl", concat!("<#global history = (history!) + 'L2'>", "<#macro m>In lib2</#macro>"));
    t.add_template("lib3.ftl", concat!("<#global history = (history!) + 'L3'>", "<#macro m>In lib3</#macro>"));

    t.add_template(
        "lib2CallsLib1.ftl",
        concat!("<#global history = (history!) + 'L2'>", "<#macro m>In lib2 (<@lib1.m/>)</#macro>"),
    );
    t.add_template(
        "lib3ImportsLib1.ftl",
        concat!(
            "<#import 'lib1.ftl' as lib1><#global history = (history!) + 'L3'>",
            "<#macro m>In lib3 (<@lib1.m/>)</#macro>"
        ),
    );

    t.add_template(
        "lib_de.ftl",
        concat!("<#global history = (history!) + 'LDe'><#assign initLocale=.locale>", "<#macro m>de</#macro>"),
    );
    t.add_template(
        "lib_en.ftl",
        concat!("<#global history = (history!) + 'LEn'><#assign initLocale=.locale>", "<#macro m>en</#macro>"),
    );
    t
}

#[test]
fn include_same_twice() {
    let t = template_test();
    t.assert_output("<#include 'inc1.ftl'>${inc1Cnt}<#include 'inc1.ftl'>${inc1Cnt}", "[inc1]1[inc1]2");
}

#[test]
fn import_same_twice() {
    let t = template_test();
    t.assert_output("<#import 'lib1.ftl' as i1>${lib1Cnt} <#import 'lib1.ftl' as i2>${lib1Cnt}", "1 1");
}

#[test]
fn import_in_main_creates_global() {
    let mut t = template_test();
    let ftl = concat!(
        "${.main.lib1???c} ${.globals.lib1???c}",
        "<#import 'lib1.ftl' as lib1> ${.main.lib1???c} ${.globals.lib1???c}"
    );
    let expected_out = "false false true true";
    t.assert_output(ftl, expected_out);
    // No difference:
    t.incompatible_improvements = V_2_3_24;
    t.assert_output(ftl, expected_out);
}

#[test]
fn import_in_main_creates_global_bugfix() {
    let mut t = template_test();
    // An import in the main namespace should create a global variable, but there's a bug where that doesn't happen
    // if the imported library was already initialized elsewhere.
    let ftl = concat!(
        "<#import 'lib3ImportsLib1.ftl' as lib3>${lib1Cnt} ${.main.lib1???c} ${.globals.lib1???c}, ",
        "<#import 'lib1.ftl' as lib1>${lib1Cnt} ${.main.lib1???c} ${.globals.lib1???c}"
    );
    t.assert_output(ftl, "1 false false, 1 true false");
    // Activate bugfix:
    t.incompatible_improvements = V_2_3_24;
    t.assert_output(ftl, "1 false false, 1 true true");
}

/// Tests the order of auto-includes and auto-imports, also that they only effect the main template directly.
#[test]
fn auto_include_and_auto_import() {
    let mut t = template_test();
    t.auto_includes.push("inc1.ftl".into());
    t.auto_includes.push("inc2.ftl".into());
    t.auto_imports.push(("lib1".into(), "lib1.ftl".into()));
    t.auto_imports.push(("lib2".into(), "lib2CallsLib1.ftl".into()));
    t.assert_output(
        "<#include 'inc3.ftl'>[main] ${inc1Cnt}, ${history}, <@lib1.m/>, <@lib2.m/>",
        "[inc1][inc2][inc3][main] 1, L1L2I, In lib1, In lib2 (In lib1)",
    );
}

/// Demonstrates design issue in FreeMarker 2.3.x where the lookupStrategy is not factored in when identifying
/// already existing namespaces.
#[test]
fn lookup_srategies_are_not_considered_properly() {
    let t = template_test();
    // As only the name of the template is used for the finding the already existing namespace, the settings that
    // influence the lookup are erroneously ignored.
    t.assert_output(
        concat!(
            "<#setting locale='en_US'><#import 'lib.ftl' as ns1>",
            "<#setting locale='de_DE'><#import 'lib.ftl' as ns2>",
            "<@ns1.m/> <@ns2.m/> ${history}"
        ),
        "en en LEn",
    );

    // The opposite of the prevous, where differn names refer to the same template after a lookup:
    t.assert_output(
        concat!(
            "<#setting locale='en_US'>",
            "<#import '*/lib.ftl' as ns1>",
            "<#import 'lib.ftl' as ns2>",
            "<@ns1.m/> <@ns2.m/> ${history}"
        ),
        "en en LEnLEn",
    );
}
