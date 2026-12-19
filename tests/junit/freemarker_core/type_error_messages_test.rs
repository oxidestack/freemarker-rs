//! `freemarker.core.TypeErrorMessagesTest` (`test/core/TypeErrorMessagesTest.java`): type errors of operators and of
//! bean methods used as values (with the `obj.something` tips), at incompatible_improvements 2.3.0.
//!
//! Ported 2 of 3 upstream methods; 2 pass.
//! Not ported: `testXMLTypeMismarches` (xml-dom: W3C DOM node wrapping, `freemarker.ext.dom`, is not carried).
//! `createDataModel()` is `createCommonTestValuesDataModel()` plus `doc`, the DOM document only that method reads.

use crate::template_test::TemplateTest;

fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.use_common_test_values_data_model();
    t
}

#[test]
fn test_numerical_binary_operator() {
    let t = t();
    t.assert_error_contains("${n - s}", &["\"-\"", "right-hand", "number", "string"]);
    t.assert_error_contains("${s - n}", &["\"-\"", "left-hand", "number", "string"]);
}

#[test]
fn test_getter_mistake() {
    let t = t();
    t.assert_error_contains(
        "${bean.getX}",
        &["${...}", "number", "string", "method", "obj.getSomething", "obj.something"],
    );
    t.assert_error_contains(
        "${1 * bean.getX}",
        &["right-hand", "number", "\\!string", "method", "obj.getSomething", "obj.something"],
    );
    t.assert_error_contains(
        "<#if bean.isB></#if>",
        &["condition", "boolean", "method", "obj.isSomething", "obj.something"],
    );
    t.assert_error_contains(
        "<#if bean.isB></#if>",
        &["condition", "boolean", "method", "obj.isSomething", "obj.something"],
    );
    t.assert_error_contains("${bean.voidM}", &["string", "method", "\\!()"]);
    t.assert_error_contains("${bean.intM}", &["string", "method", "obj.something()"]);
    t.assert_error_contains("${bean.intMP}", &["string", "method", "obj.something(params)"]);
}
