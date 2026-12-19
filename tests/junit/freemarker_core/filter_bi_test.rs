//! `freemarker.core.FilterBiTest` (`test/core/FilterBiTest.java`): `?filter` with a lambda, a `#function` and a Java
//! method, listed lazily and assigned eagerly; number elements; error messages; a value that is both a sequence and a
//! collection; a non-list collection.
//!
//! Ported 7 of 7 upstream methods; 7 pass.
//! The class wraps with `DefaultObjectWrapper(2.3.28)` and `forceLegacyNonListCollections=false`. Its `List`s are
//! `DefaultListAdapter` sequences there and `SimpleSequence`s from freemarker-rs's 2.3.0 [`wrap`]: both are sequences,
//! and no assertion looks at the class. Its `ImmutableSet` (`testNonSequenceInput`) is a
//! [`DefaultNonListCollectionAdapter`], as that wrapper makes it. `FilterObject` is a [`Bean`] with the same public
//! methods; `SequenceAndCollection` is a Rust model that is both a sequence and a collection.

use freemarker::beans::{Bean, DefaultNonListCollectionAdapter, JClass, JavaValue, wrap};
use freemarker::model::{CollectionModel, Model, ModelResult, SequenceModel, SimpleScalar, TemplateModel};
use freemarker::number::Number;
use std::rc::Rc;

use crate::template_test::TemplateTest;

fn list(items: Vec<JavaValue>) -> Model {
    wrap(JavaValue::List(items)).unwrap().unwrap()
}

fn strings(items: &[&str]) -> Vec<JavaValue> {
    items.iter().map(|s| JavaValue::String(s.to_string())).collect()
}

/// `TEST_PARAMS`: the list and the expected result.
const TEST_PARAMS: &[(&[&str], &str)] = &[
    (&["a", "aX", "bX", "b", "cX", "c"], "a, b, c"),
    (&["a", "b", "c"], "a, b, c"),
    (&["aX", "bX", "a", "b", "c", "cX", "cX"], "a, b, c"),
    (&["aX", "bX", "cX"], ""),
    (&[], ""),
];

/// `FilterObject`.
fn filter_object() -> Model {
    Bean::new("freemarker.core.FilterBiTest$FilterObject", "freemarker.core.FilterBiTest$FilterObject@1")
        .method("noX", &[JClass::String], false, JClass::PrimBoolean, |a| {
            let JavaValue::String(s) = &a[0] else { unreachable!() };
            Ok(JavaValue::Boolean(!s.contains('X')))
        })
        .method("isInteger", &[JClass::PrimDouble], false, JClass::PrimBoolean, |a| {
            let n = a[0].as_number().unwrap().to_f64();
            Ok(JavaValue::Boolean(n == n as i32 as f64))
        })
        .model()
}

#[test]
fn test_filter_with_lambda() {
    let mut t = TemplateTest::default();
    for &(xs, result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(strings(xs)));
        t.assert_output("<#list xs?filter(it -> !it?contains('X')) as x>${x}<#sep>, </#list>", result);
        t.assert_output(concat!("<#assign fxs = xs?filter(it -> !it?contains('X'))>", "${fxs?join(', ')}"), result);
    }
}

#[test]
fn test_filter_with_function() {
    let mut t = TemplateTest::default();
    for &(xs, result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(strings(xs)));
        let function_def = "<#function noX s><#return !s?contains('X')></#function>";
        t.assert_output(&format!("{function_def}<#list xs?filter(noX) as x>${{x}}<#sep>, </#list>"), result);
        t.assert_output(&format!("{function_def}<#assign fxs = xs?filter(noX)>${{fxs?join(', ')}}"), result);
    }
}

#[test]
fn test_filter_with_method() {
    let mut t = TemplateTest::default();
    for &(xs, result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(strings(xs)));
        t.add_to_data_model("obj", filter_object());
        t.assert_output("<#list xs?filter(obj.noX) as x>${x}<#sep>, </#list>", result);
        t.assert_output(concat!("<#assign fxs = xs?filter(obj.noX)>", "${fxs?join(', ')}"), result);
    }
}

#[test]
fn test_with_number_elements() {
    let mut t = TemplateTest::default();
    let int = |n: i32| JavaValue::Number(Number::Int(n));
    let double = |d: f64| JavaValue::Number(Number::Double(d));
    t.add_to_data_model("xs", list(vec![int(1), double(1.5), int(2), double(2.3), int(3)]));
    t.add_to_data_model("obj", filter_object());
    t.assert_output("<#list xs?filter(n -> n == n?int) as x>${x}<#sep>, </#list>", "1, 2, 3");
    t.assert_output(
        concat!(
            "<#function isInteger n><#return n == n?int></#function>",
            "<#list xs?filter(isInteger) as x>${x}<#sep>, </#list>"
        ),
        "1, 2, 3",
    );
    t.assert_output("<#list xs?filter(obj.isInteger) as x>${x}<#sep>, </#list>", "1, 2, 3");
}

#[test]
fn test_error_messages() {
    let t = TemplateTest::default();
    t.assert_error_contains_class(
        "${1?filter(it -> true)}",
        "freemarker.template.TemplateException",
        &["sequence or collection", "number"],
    );
    t.assert_error_contains_class(
        "${[]?filter(1)}",
        "freemarker.template.TemplateException",
        &["method or function or lambda", "number"],
    );
    t.assert_error_contains_class(
        "${['x']?filter(it -> 1)}",
        "freemarker.template.TemplateException",
        &["boolean", "number"],
    );
    t.assert_error_contains_class(
        "<#function f></#function>${['x']?filter(f)}",
        "freemarker.template.TemplateException",
        &["Function", "0 parameters", "1"],
    );
    t.assert_error_contains_class(
        "<#function f x y z></#function>${['x']?filter(f)}",
        "freemarker.template.TemplateException",
        &["function", "parameter \"y\""],
    );
    t.assert_error_contains_class(
        "<#function f x></#function>${['x']?filter(f)}",
        "freemarker.template.TemplateException",
        &["boolean", "null"],
    );
    t.assert_error_contains_class(
        "${[]?filter(() -> true)}",
        "ParseException",
        &["lambda", "1 parameter", "declared 0"],
    );
    t.assert_error_contains_class(
        "${[]?filter((i, j) -> true)}",
        "ParseException",
        &["lambda", "1 parameter", "declared 2"],
    );
}

/// `SequenceAndCollection`: a `TemplateSequenceModel` and a `TemplateCollectionModel` of "a", "b".
struct SequenceAndCollection;

impl TemplateModel for SequenceAndCollection {
    fn class_name(&self) -> &str {
        "freemarker.core.FilterBiTest$SequenceAndCollection"
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl SequenceModel for SequenceAndCollection {
    fn size(&self) -> ModelResult<usize> {
        Ok(2)
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        Ok(match index {
            0 => Some(SimpleScalar::model("a")),
            1 => Some(SimpleScalar::model("b")),
            _ => None,
        })
    }
}

impl CollectionModel for SequenceAndCollection {
    /// `iterator()`: a `SequenceIterator` over this sequence.
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        (0..SequenceModel::size(self)?).map(|i| SequenceModel::get(self, i)).collect()
    }
}

#[test]
fn test_sequence_and_collection_target() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("xs", Rc::new(SequenceAndCollection));
    t.assert_output("${xs?filter(x -> x != 'a')?join(', ')}", "b");
    t.assert_output("<#assign xs2 = xs?filter(x -> x != 'a')>${xs2?join(', ')}", "b");
}

#[test]
fn test_non_sequence_input() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("coll", DefaultNonListCollectionAdapter::adapt(strings(&["a", "b", "c"])));
    t.assert_error_contains("${coll?filter(it -> it != 'a')[0]}", &["sequence", "evaluated to a collection"]);
    t.assert_error_contains(
        "[#ftl][#assign t = coll?filter(it -> it != 'a')]",
        &["lazy transformation", "?sequence", "[#list"],
    );
    t.assert_output("${coll?sequence?filter(it -> it != 'a')[0]}", "b");
    t.assert_output("${coll?filter(it -> it != 'a')?sequence[0]}", "b");
    t.assert_output("<#list coll?filter(it -> it != 'a') as it>${it}</#list>", "bc");
}
