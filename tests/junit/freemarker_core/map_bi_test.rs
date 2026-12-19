//! `freemarker.core.MapBiTest` (`test/core/MapBiTest.java`): `?map` with a lambda, a `#function` and a Java method,
//! listed lazily and assigned eagerly; number and bean elements; the built-ins that consume a `?map` result lazily;
//! error messages; a non-list collection.
//!
//! Ported 8 of 8 upstream methods; 8 pass.
//! The class wraps with `DefaultObjectWrapper(2.3.28)` and `forceLegacyNonListCollections=false`. Its `List`s are
//! `DefaultListAdapter` sequences there and `SimpleSequence`s from freemarker-rs's 2.3.0 [`wrap`]: both are sequences,
//! and no assertion looks at the class. Its `ImmutableSet` (`testNonSequenceInput`) is a
//! [`DefaultNonListCollectionAdapter`], as that wrapper makes it. `MapperObject` and `User` are [`Bean`]s with the
//! same public methods.

use freemarker::beans::{Bean, BeanModel, DefaultNonListCollectionAdapter, JClass, JavaValue, wrap};
use freemarker::model::{Model, TemplateModel};
use freemarker::number::{BigDecimal, Number};
use num_bigint::BigInt;

use crate::template_test::TemplateTest;

fn list(items: Vec<JavaValue>) -> Model {
    wrap(JavaValue::List(items)).unwrap().unwrap()
}

fn strings(items: &[&str]) -> Vec<JavaValue> {
    items.iter().map(|s| JavaValue::String(s.to_string())).collect()
}

/// `TEST_PARAMS`: the list and the expected result.
const TEST_PARAMS: &[(&[&str], &str)] = &[(&["a", "b", "c"], "A, B, C"), (&["a"], "A"), (&[], "")];

/// `createConfiguration()`: number_format "0.####", boolean_format "c".
fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.number_format = Some("0.####".into());
    t.boolean_format = Some("c".into());
    t
}

const USER: &str = "freemarker.core.MapBiTest$User";

/// `MapperObject`.
fn mapper_object() -> Model {
    Bean::new("freemarker.core.MapBiTest$MapperObject", "freemarker.core.MapBiTest$MapperObject@1")
        .method("toUpper", &[JClass::String], false, JClass::String, |a| {
            let JavaValue::String(s) = &a[0] else { unreachable!() };
            Ok(JavaValue::String(s.to_uppercase()))
        })
        .method("tenTimes", &[JClass::BigDecimal], false, JClass::BigDecimal, |a| {
            let Some(Number::BigDecimal(n)) = a[0].as_number() else { unreachable!() };
            Ok(JavaValue::Number(Number::BigDecimal(move_point_right_1(n))))
        })
        .method("extractName", &[JClass::Host(USER.into())], false, JClass::String, |a| {
            let JavaValue::Bean(user) = &a[0] else { unreachable!() };
            // user.getName()
            let name = BeanModel::new(user.clone()).as_hash().unwrap().get("name")?.unwrap();
            Ok(JavaValue::String(name.as_scalar().unwrap().get_as_string()?.unwrap()))
        })
        .model()
}

/// `BigDecimal.movePointRight(1)`: the scale lowered by one, but not below 0.
fn move_point_right_1(n: &BigDecimal) -> BigDecimal {
    if n.scale >= 1 {
        BigDecimal::new(n.unscaled.clone(), n.scale - 1)
    } else {
        BigDecimal::new(&n.unscaled * BigInt::from(10), n.scale)
    }
}

/// `new User(name)`.
fn user(name: &'static str) -> JavaValue {
    JavaValue::Bean(std::rc::Rc::new(Bean::new(USER, format!("{USER}@{name}")).getter(
        "getName",
        JClass::String,
        move || Ok(JavaValue::String(name.into())),
    )))
}

#[test]
fn test_filter_with_lambda() {
    let mut t = t();
    for &(xs, result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(strings(xs)));
        // Lazy:
        t.assert_output("<#list xs?map(it -> it?upperCase) as x>${x}<#sep>, </#list>", result);
        // Eager:
        t.assert_output(concat!("<#assign fxs = xs?map(it -> it?upperCase)>", "${fxs?join(', ')}"), result);
    }
}

#[test]
fn test_filter_with_function() {
    let mut t = t();
    for &(xs, result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(strings(xs)));
        let function_def = "<#function toUpper s><#return s?upperCase></#function>";
        // Lazy:
        t.assert_output(&format!("{function_def}<#list xs?map(toUpper) as x>${{x}}<#sep>, </#list>"), result);
        // Eager:
        t.assert_output(&format!("{function_def}<#assign fxs = xs?map(toUpper)>${{fxs?join(', ')}}"), result);
    }
}

#[test]
fn test_filter_with_method() {
    let mut t = t();
    for &(xs, result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(strings(xs)));
        t.add_to_data_model("obj", mapper_object());
        // Lazy:
        t.assert_output("<#list xs?map(obj.toUpper) as x>${x}<#sep>, </#list>", result);
        // Eager:
        t.assert_output(concat!("<#assign fxs = xs?map(obj.toUpper)>", "${fxs?join(', ')}"), result);
    }
}

#[test]
fn test_with_number_elements() {
    let mut t = t();
    t.add_to_data_model(
        "xs",
        list(vec![
            JavaValue::Number(Number::Int(1)),
            JavaValue::Number(Number::Double(1.55)),
            JavaValue::Number(Number::Int(3)),
        ]),
    );
    t.add_to_data_model("obj", mapper_object());
    t.assert_output("<#list xs?map(n -> n * 10) as x>${x}<#sep>, </#list>", "10, 15.5, 30");
    t.assert_output(
        concat!(
            "<#function tenTimes n><#return n * 10></#function>",
            "<#list xs?map(tenTimes) as x>${x}<#sep>, </#list>"
        ),
        "10, 15.5, 30",
    );
    t.assert_output("<#list xs?map(obj.tenTimes) as x>${x}<#sep>, </#list>", "10, 15.5, 30");
}

#[test]
fn test_with_bean_elements() {
    let mut t = t();
    t.add_to_data_model("xs", list(vec![user("a"), user("b"), user("c")]));
    t.add_to_data_model("obj", mapper_object());
    t.assert_output("<#list xs?map(user -> user.name) as x>${x}<#sep>, </#list>", "a, b, c");
    t.assert_output(
        concat!(
            "<#function extractName user><#return user.name></#function>",
            "<#list xs?map(extractName) as x>${x}<#sep>, </#list>"
        ),
        "a, b, c",
    );
    t.assert_output("<#list xs?map(obj.extractName) as x>${x}<#sep>, </#list>", "a, b, c");
}

#[test]
fn test_built_ins_that_allow_lazy_eval() {
    let t = t();
    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x};'><#return x * 10></#function>",
            "${(1..3)?map(tenTimes)?first} ${s}"
        ),
        "10 1;",
    );

    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x};'><#return x * 10></#function>",
            "${(1..3)?map(tenTimes)?seqContains(20)} ${s}"
        ),
        "true 1;2;",
    );

    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x};'><#return x * 10></#function>",
            "${(1..3)?map(tenTimes)?seqIndexOf(20)} ${s}"
        ),
        "1 1;2;",
    );

    t.assert_output(
        concat!(
            "",
            "<#assign s = ''>",
            "<#function tenTimes(x)><#assign s += '${x};'><#return x * 10></#function>",
            "${[1, 2, 3, 2, 5]?map(tenTimes)?seqLastIndexOf(20)} ${s}"
        ),
        "3 1;2;3;2;5;",
    );

    // For these this test can't check that there was no sequence built, but at least we know they are working:
    t.assert_output("${(1..3)?map(it -> it * 10)?min}", "10");
    t.assert_output("${(1..3)?map(it -> it * 10)?max}", "30");
    t.assert_output("${(1..3)?map(it -> it * 10)?join(', ')}", "10, 20, 30");
}

#[test]
fn test_error_messages() {
    let t = t();
    const TE: &str = "freemarker.template.TemplateException";
    t.assert_error_contains_class("${1?map(it -> it)}", TE, &["sequence or collection", "number"]);
    t.assert_error_contains_class("${[]?map(1)}", TE, &["method or function or lambda", "number"]);
    t.assert_error_contains_class("<#function f></#function>${['x']?map(f)}", TE, &["Function", "0 parameters", "1"]);
    t.assert_error_contains_class(
        "<#function f x y z></#function>${['x']?map(f)}",
        TE,
        &["function", "parameter \"y\""],
    );
    t.assert_error_contains_class("<#function f x></#function>${['x']?map(f)}", TE, &["null"]);
    t.assert_error_contains_class("${[]?map(() -> 1)}", "ParseException", &["lambda", "1 parameter", "declared 0"]);
    t.assert_error_contains_class("${[]?map((i, j) -> 1)}", "ParseException", &["lambda", "1 parameter", "declared 2"]);
}

#[test]
fn test_non_sequence_input() {
    let mut t = t();
    t.add_to_data_model("coll", DefaultNonListCollectionAdapter::adapt(strings(&["a", "b", "c"])));
    t.assert_error_contains("${coll?map(it -> it?upperCase)[0]}", &["sequence", "evaluated to an extended_collection"]);
    t.assert_error_contains(
        "[#ftl][#assign t = coll?map(it -> it?upperCase)]",
        &["lazy transformation", "?sequence", "[#list"],
    );
    t.assert_output("${coll?sequence?map(it -> it?upperCase)[0]}", "A");
    t.assert_output("${coll?map(it -> it?upperCase)?sequence[0]}", "A");
    t.assert_output("<#list coll?map(it -> it?upperCase) as it>${it}</#list>", "ABC");
}
