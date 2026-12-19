//! `freemarker.core.ASTBasedErrorMessagesTest` (`test/core/ASTBasedErrorMessagesTest.java`): invalid-reference
//! messages that quote the failing expression, and the pre-2.3.21 overload-selection error, at incompatible_improvements
//! 2.3.0.
//!
//! Ported 6 of 6 upstream methods; 6 pass.
//! `createDataModel()` is `createCommonTestValuesDataModel()` plus `overloads`, an `Overloads` POJO with `m(String)` and
//! `m(int)`, wrapped by `DefaultObjectWrapper` 2.3.0 (described to [`freemarker::beans`] as a [`Bean`]).

use freemarker::beans::{Bean, JClass};

use crate::template_test::TemplateTest;

fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.use_common_test_values_data_model();
    const CLASS: &str = "freemarker.core.ASTBasedErrorMessagesTest$Overloads";
    let overloads = Bean::new(CLASS, format!("{CLASS}@4e25154f"))
        .void_method("m", &[JClass::String], false, |_| Ok(()))
        .void_method("m", &[JClass::PrimInt], false, |_| Ok(()))
        .model();
    t.add_to_data_model("overloads", overloads);
    t
}

#[test]
fn test_overload_selection_error() {
    t().assert_error_contains("${overloads.m(null)}", &["2.3.21", "overloaded"]);
}

#[test]
fn test_invalid_ref_basic() {
    let t = t();
    t.assert_error_contains("${foo}", &["foo", "specify a default"]);
    t.assert_error_contains("${map[foo]}", &["foo", "\\!map[", "specify a default"]);
}

#[test]
fn test_invalid_ref_dollar() {
    let t = t();
    t.assert_error_contains("${$x}", &["$x", "must not start with \"$\"", "specify a default"]);
    t.assert_error_contains("${map.$x}", &["map.$x", "must not start with \"$\"", "specify a default"]);
}

#[test]
fn test_invalid_ref_after_dot() {
    t().assert_error_contains("${map.foo.bar}", &["map.foo", "\\!foo.bar", "after the last dot", "specify a default"]);
}

#[test]
fn test_invalid_ref_in_square_brackets() {
    t().assert_error_contains("${map['foo']}", &["map", "final [] step", "specify a default"]);
}

#[test]
fn test_invalid_ref_size() {
    let t = t();
    t.assert_error_contains("${map.size()}", &["map.size", "?size", "specify a default"]);
    t.assert_error_contains("${map.length()}", &["map.length", "?length", "specify a default"]);
}
