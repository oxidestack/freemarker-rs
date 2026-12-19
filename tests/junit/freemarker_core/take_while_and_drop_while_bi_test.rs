//! `freemarker.core.TakeWhileAndDropWhileBiTest` (`test/core/TakeWhileAndDropWhileBiTest.java`): `?takeWhile` and
//! `?dropWhile` with lambdas, listed lazily and assigned eagerly, chained, and by their snake case names.
//!
//! Ported 4 of 4 upstream methods; 4 pass.
//! The class wraps with `DefaultObjectWrapper(2.3.28)` and `forceLegacyNonListCollections=false`; its data are all
//! `List`s, which that wrapper exposes as `DefaultListAdapter` sequences and freemarker-rs's 2.3.0 [`wrap`] as
//! `SimpleSequence`s: both are sequences, and no assertion looks at the class.

use freemarker::beans::{JavaValue, wrap};
use freemarker::model::Model;
use freemarker::number::Number;

use crate::template_test::TemplateTest;

fn list(items: &[&str]) -> Model {
    wrap(JavaValue::List(items.iter().map(|s| JavaValue::String(s.to_string())).collect())).unwrap().unwrap()
}

fn int_list(items: &[i32]) -> Model {
    wrap(JavaValue::List(items.iter().map(|&n| JavaValue::Number(Number::Int(n))).collect())).unwrap().unwrap()
}

/// `TEST_PARAMS`: list, `takeWhile` result, `dropWhile` result.
const TEST_PARAMS: &[(&[&str], &str, &str)] = &[
    (&[], "", ""),
    (&["a"], "a", "a"),
    (&["a", "b", "c"], "a, b, c", "a, b, c"),
    (&["aX"], "", ""),
    (&["aX", "b"], "", "b"),
    (&["aX", "b", "c"], "", "b, c"),
    (&["a", "bX", "c"], "a", "a, bX, c"),
    (&["a", "b", "cX"], "a, b", "a, b, cX"),
    (&["aX", "bX", "c"], "", "c"),
    (&["aX", "bX", "cX"], "", ""),
    (&["aX", "b", "cX"], "", "b, cX"),
];

#[test]
fn test_take_while() {
    let mut t = TemplateTest::default();
    for &(xs, take_while_result, _) in TEST_PARAMS {
        t.add_to_data_model("xs", list(xs));
        t.assert_output("<#list xs?takeWhile(it -> !it?contains('X')) as x>${x}<#sep>, </#list>", take_while_result);
        t.assert_output(
            concat!("<#assign fxs = xs?takeWhile(it -> !it?contains('X'))>", "${fxs?join(', ')}"),
            take_while_result,
        );
    }
}

#[test]
fn test_drop_while() {
    let mut t = TemplateTest::default();
    for &(xs, _, drop_while_result) in TEST_PARAMS {
        t.add_to_data_model("xs", list(xs));
        t.assert_output("<#list xs?dropWhile(it -> it?contains('X')) as x>${x}<#sep>, </#list>", drop_while_result);
        t.assert_output(
            concat!("<#assign fxs = xs?dropWhile(it -> it?contains('X'))>", "${fxs?join(', ')}"),
            drop_while_result,
        );
    }
}

// Chaining the two built-ins is not a special case, but, in the hope of running into some bugs, we test that too.
#[test]
fn test_between() {
    let mut t = TemplateTest::default();
    let ftl = "<#list xs?dropWhile(it -> it < 0)?takeWhile(it -> it >= 0) as x>${x}<#sep>, </#list>";

    t.add_to_data_model("xs", int_list(&[-1, -2, 3, 4, -5, -6]));
    t.assert_output(ftl, "3, 4");

    t.add_to_data_model("xs", int_list(&[-1, -2, -5, -6]));
    t.assert_output(ftl, "");

    t.add_to_data_model("xs", int_list(&[1, 2, 3]));
    t.assert_output(ftl, "1, 2, 3");

    t.add_to_data_model("xs", int_list(&[]));
    t.assert_output(ftl, "");
}

#[test]
fn test_snake_case_names() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("xs", int_list(&[-1, -2, 3, 4, -5, -6]));
    t.assert_output("<#list xs?drop_while(it -> it < 0)?take_while(it -> it >= 0) as x>${x}<#sep>, </#list>", "3, 4");
}
