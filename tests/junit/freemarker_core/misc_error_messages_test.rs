//! `freemarker.core.MiscErrorMessagesTest` (`test/core/MiscErrorMessagesTest.java`): string index, numerical hash key
//! and arithmetic errors, incremental assignments outside their scope, and `#assign ... in` a non-namespace, at
//! incompatible_improvements 2.3.0.
//!
//! Ported 6 of 7 upstream methods; 6 pass.
//! Not ported: `wrongTemplateNameFormat` (java-config: `setTemplateNameFormat(TemplateNameFormat.DEFAULT_2_4_0)`, a
//! name format freemarker-rs doesn't carry; Keycloak keeps `DEFAULT_2_3_0`).

use crate::template_test::TemplateTest;

#[test]
fn string_index_out_of_bounds() {
    TemplateTest::default().assert_error_contains("${'foo'[10]}", &["length", "3", "10", "String index out of"]);
}

#[test]
fn numerical_key_hint() {
    TemplateTest::default().assert_error_contains("${{}[10]}", &["[]", "?api"]);
}

#[test]
fn arithetic_exception() {
    let e = TemplateTest::default().assert_error_contains("<#assign x = 0>\n${1 / x}", &["Arithmetic"]);
    // assertThat(e, instanceOf(TemplateException.class))
    assert!(e.class.starts_with("freemarker.") && e.class != "freemarker.core.ParseException", "{}", e.class);
    assert_eq!(e.position.map(|p| p.line), Some(2));
}

#[test]
fn incremental_assignments_test() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#assign x++>", &["\"x\"", "++", "template namespace"]);
    t.assert_error_contains("<#global x += 2>", &["\"x\"", "+=", "global scope"]);
    t.assert_error_contains("<#macro m><#local x--></#macro><@m/>", &["\"x\"", "--", "local scope"]);
}

#[test]
fn assignment_namespace_checks() {
    let t = TemplateTest::default();
    t.assert_error_contains_class("<#assign x = 1 in noSuchVar>", "InvalidReferenceException", &["noSuchVar"]);
    t.assert_error_contains_class("<#assign x =1 in 'notANamespace'>", "NonNamespaceException", &["notANamespace"]);
}

#[test]
fn block_assignment_namespace_checks() {
    let t = TemplateTest::default();
    t.assert_error_contains_class("<#assign x in noSuchVar>1</#assign>", "InvalidReferenceException", &["noSuchVar"]);
    t.assert_error_contains_class(
        "<#assign x in 'notANamespace'>1</#assign>",
        "NonNamespaceException",
        &["notANamespace"],
    );
}
