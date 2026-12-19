//! `freemarker.core.NullTransparencyTest` (`test/core/NullTransparencyTest.java`): a `null` lambda argument never
//! falls back to a higher scope variable of the same name; a `null` loop variable does, unless
//! `fallback_on_null_loop_variable` is off.
//!
//! Ported 2 of 2 upstream methods; 2 pass.
//! `createDataModel()`'s `HashMap` holds an `ArrayList` and a `LinkedHashMap` with `null`s, which the
//! `DefaultObjectWrapper` 2.3.0 wraps ([`wrap`]).

use freemarker::beans::{JavaValue, wrap};

use crate::template_test::TemplateTest;

/// `createDataModel()`.
fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    let s = |v: &str| JavaValue::String(v.into());

    let list = vec![s("a"), JavaValue::Null, s("b")];
    t.add_to_data_model("list", wrap(JavaValue::List(list)).unwrap().unwrap());

    let map = vec![(s("ak"), s("av")), (JavaValue::Null, s("bv")), (s("ck"), JavaValue::Null)];
    t.add_to_data_model("map", wrap(JavaValue::Map { entries: map, sorted: false }).unwrap().unwrap());
    t
}

#[test]
fn test_without_clashing_higher_scope_var() {
    let mut t = t();
    assert!(t.fallback_on_null_loop_variable);
    test_lambda_arguments(&t);
    test_loop_variables(&t, "null");

    t.fallback_on_null_loop_variable = false;
    test_lambda_arguments(&t);
    test_loop_variables(&t, "null");
}

#[test]
fn test_with_clashing_higher_scope_var() {
    let mut t = t();
    t.add_to_data_model("it", wrap(JavaValue::String("fallback".into())).unwrap().unwrap());

    assert!(t.fallback_on_null_loop_variable);
    test_lambda_arguments(&t);
    test_loop_variables(&t, "fallback");

    t.fallback_on_null_loop_variable = false;
    test_lambda_arguments(&t);
    test_loop_variables(&t, "null");
}

// Lambdas arguments never fall back on null, as there was no backward compatibility constraint:
#[track_caller]
fn test_lambda_arguments(t: &TemplateTest) {
    t.assert_output("<#list list?filter(it -> it??) as it>${it!'null'}<#sep>, </#list>", "a, b");
    t.assert_output("<#list list?takeWhile(it -> it??) as it>${it!'null'}<#sep>, </#list>", "a");
    t.assert_output("<#list list?map(it -> it!'null') as it>${it}<#sep>, </#list>", "a, null, b");
}

// Loop variables by default fallback on null, for backward compatibility
#[track_caller]
fn test_loop_variables(t: &TemplateTest, expected_fallback: &str) {
    t.assert_output("<#list list as it>${it!'null'}<#sep>, </#list>", &format!("a, {expected_fallback}, b"));
    t.assert_output(
        "<#list list><#items as it>${it!'null'}<#sep>, </#items></#list>",
        &format!("a, {expected_fallback}, b"),
    );

    t.assert_output("<#list map?values as it>${it!'null'}<#sep>, </#list>", &format!("av, bv, {expected_fallback}"));
    t.assert_output(
        "<#list map as k, it>${k!'null'}=${it!'null'}<#sep>, </#list>",
        &format!("ak=av, null=bv, ck={expected_fallback}"),
    );
    t.assert_output(
        "<#list map><#items as k, it>${k!'null'}=${it!'null'}<#sep>, </#items></#list>",
        &format!("ak=av, null=bv, ck={expected_fallback}"),
    );

    t.assert_output("<#list map?keys as it>${it!'null'}<#sep>, </#list>", &format!("ak, {expected_fallback}, ck"));
    t.assert_output(
        "<#list map as it, v>${it!'null'}=${v!'null'}<#sep>, </#list>",
        &format!("ak=av, {expected_fallback}=bv, ck=null"),
    );
    t.assert_output(
        "<#list map><#items as it, v>${it!'null'}=${v!'null'}<#sep>, </#items></#list>",
        &format!("ak=av, {expected_fallback}=bv, ck=null"),
    );

    t.assert_output(
        concat!("", "<#macro loop><#nested 1>, <#nested totallyMissing></#macro>\n", "<@loop; it>${it!'null'}</@loop>"),
        &format!("1, {expected_fallback}"),
    );
}
