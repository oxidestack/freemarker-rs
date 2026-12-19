//! `freemarker.core.WithArgsBuiltInTest` (`test/core/WithArgsBuiltInTest.java`): `?with_args` and
//! `?with_args_last` on macros, functions, Java methods, a legacy `TemplateMethodModel` and a
//! `TemplateDirectiveModel`, named and positional, with nulls and catch-all parameters.
//!
//! Ported 18 of 18 upstream methods; 18 pass.
//! The inventory left out `testLegacyMethod`, `testTemplateDirectiveModel` and `testTemplateDirectiveModelWithArgsLast`
//! as java-api; their Java models are test classes that a Rust model reproduces through freemarker-rs's own model API
//! ([`MethodModel::wants_strings`], [`DirectiveModel`]), so they are ported too. `callables.ftl` is auto-included, as
//! upstream's `createConfiguration()` does. `MethodHolder` is a [`Bean`] with the same public methods; Java
//! `HashMap`/`LinkedHashMap`/`List` values wrap into `SimpleHash`/`SimpleSequence` (`DefaultObjectWrapper` 2.3.0).

use std::rc::Rc;

use freemarker::beans::{Bean, JClass, JavaValue, java_to_string};
use freemarker::engine::{DirectiveCall, DirectiveModel, Flow};
use freemarker::model::{
    Args, MethodModel, Model, ModelError, ModelResult, SimpleHash, SimpleNumber, SimpleScalar, SimpleSequence,
    TemplateModel,
};

use crate::template_test::TemplateTest;

/// `PRINT_O`.
macro_rules! print_o {
    () => {
        concat!(
            "o=<#if o?isSequence>[<#list o as v>${v!'null'}<#sep>, </#list>]",
            "<#else>{<#list o as k,v>${k}=${v!'null'}<#sep>, </#list>}",
            "</#if>"
        )
    };
}

/// `createConfiguration()`.
fn template_test() -> TemplateTest {
    let mut t = TemplateTest::default();
    t.add_template(
        "callables.ftl",
        concat!(
            "",
            // Macro with default:
            "<#macro m a b c='d3'>",
            "a=${a}; b=${b}; c=${c}",
            "</#macro>",
            // Macro with Catch-All:
            "<#macro mCA a b o...>",
            "a=${a}; b=${b}; ",
            print_o!(),
            "</#macro>",
            // Macro with Catch-All Only:
            "<#macro mCAO o...>",
            print_o!(),
            "</#macro>",
            // Function with default:
            "<#function f(a, b, c='d3')>",
            "<#return 'a=${a}; b=${b}; c=${c}'>",
            "</#function>",
            // Function with Catch-All:
            "<#function fCA(a, b, o...)>",
            "<#local r>",
            "a=${a}; b=${b}; ",
            print_o!(),
            "</#local>",
            "<#return r>",
            "</#function>",
            // Function with Catch-All Only:
            "<#function fCAO(o...)>",
            "<#local r>",
            print_o!(),
            "</#local>",
            "<#return r>",
            "</#function>"
        ),
    );
    t.auto_includes = vec!["callables.ftl".into()];
    t
}

/// A Java `List<Integer>` (`Arrays.asList`, `ArrayList`) wrapped.
fn list(items: &[Option<i32>]) -> Model {
    SimpleSequence::model(items.iter().map(|i| i.map(SimpleNumber::model)).collect())
}

/// A Java `Map<String, Integer>` (`HashMap`, `LinkedHashMap`) wrapped.
fn hash(entries: &[(&str, Option<i32>)]) -> Model {
    let h = SimpleHash::new();
    for (k, v) in entries {
        match v {
            Some(v) => h.put(k, SimpleNumber::model(*v)),
            None => h.put_null(k),
        }
    }
    Rc::new(h)
}

/// `MethodHolder`.
fn method_holder() -> Model {
    let s = |v: &JavaValue| java_to_string(v);
    let int = JClass::PrimInt;
    Bean::new("freemarker.core.WithArgsBuiltInTest$MethodHolder", "freemarker.core.WithArgsBuiltInTest$MethodHolder@1")
        .method("m3p", &[int.clone(), int.clone(), int.clone()], false, JClass::String, move |a| {
            Ok(JavaValue::String(format!("{}, {}, {}", s(&a[0])?, s(&a[1])?, s(&a[2])?)))
        })
        .method("m0p", &[], false, JClass::String, |_| Ok(JavaValue::String("OK".into())))
        .method("mVA", &[int.clone(), int.clone(), JClass::array_of(int.clone())], true, JClass::String, move |a| {
            let others = match &a[2] {
                JavaValue::Array(_, items) => items.clone(),
                _ => panic!("varargs not passed as an array"),
            };
            let others: Vec<String> = others.iter().map(s).collect::<ModelResult<_>>()?;
            Ok(JavaValue::String(format!("{}, {}, o=[{}]", s(&a[0])?, s(&a[1])?, others.join(", "))))
        })
        .method("mNullable", &[JClass::Integer, JClass::Integer, JClass::Integer], false, JClass::String, move |a| {
            Ok(JavaValue::String(format!("{}, {}, {}", s(&a[0])?, s(&a[1])?, s(&a[2])?)))
        })
        .model()
}

/// `LegacyMethodModel`: a `TemplateMethodModel` (not `Ex`), so it gets its arguments as strings; it returns
/// `arguments.toString()`.
struct LegacyMethodModel;

impl TemplateModel for LegacyMethodModel {
    fn class_name(&self) -> &str {
        "freemarker.core.WithArgsBuiltInTest$LegacyMethodModel"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for LegacyMethodModel {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let mut strings = Vec::new();
        for a in &args {
            match a.as_ref().and_then(|a| a.as_scalar()) {
                Some(s) => strings.push(s.get_as_string()?.unwrap_or_default()),
                None => return Err(ModelError::new("Arguments should be String-s")),
            }
        }
        Ok(Some(SimpleScalar::model(format!("[{}]", strings.join(", ")))))
    }
    fn wants_strings(&self) -> bool {
        true
    }
}

/// `TestTemplateDirectiveModel`: prints its parameters, sets up to two loop variables to 11 and 22, renders its body.
struct TestTemplateDirectiveModel;

impl TemplateModel for TestTemplateDirectiveModel {
    fn class_name(&self) -> &str {
        "freemarker.core.WithArgsBuiltInTest$TestTemplateDirectiveModel"
    }
    fn as_directive(&self) -> Option<&dyn DirectiveModel> {
        Some(self)
    }
}

impl DirectiveModel for TestTemplateDirectiveModel {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        let mut parts = Vec::new();
        for (key, value) in call.params.clone() {
            let v = match &value {
                Some(v) => call.coerce_to_plain_text(v)?,
                None => "null".to_string(),
            };
            parts.push(format!("{key}={v}"));
        }
        call.write(&format!("{{{}}}", parts.join(", ")));

        if !call.loop_vars.is_empty() {
            call.loop_vars[0] = Some(SimpleNumber::model(11));
            if call.loop_vars.len() > 1 {
                call.loop_vars[1] = Some(SimpleNumber::model(22));
                if call.loop_vars.len() > 2 {
                    return Err(call.model_error("Too many loop vars"));
                }
            }
        }

        call.write("{");
        if call.has_body() {
            call.render_body()?;
        }
        call.write("}");
        Ok(())
    }
}

#[test]
fn test_macro_with_named_with_args() {
    let mut t = template_test();
    t.assert_output("<@m b=2 a=1 />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgs({'b': 2, 'a': 1}) />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgs({'b': 2, 'a': 1}) a=11 />", "a=11; b=2; c=d3");
    t.assert_output("<@m?withArgs({'b': 2, 'a': 1}) a=11 b=22 />", "a=11; b=22; c=d3");
    t.assert_output("<@m?withArgs({'b': 2, 'c': 3}) a=1 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgs({}) b=2 c=3 a=1 />", "a=1; b=2; c=3");

    t.assert_output("<@mCA a=1 b=2 />", "a=1; b=2; o={}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2}) />", "a=1; b=2; o={}");
    t.assert_output("<@mCA?withArgs({'a': 1}) b=2 />", "a=1; b=2; o={}");
    t.assert_output("<@mCA?withArgs({}) a=1 b=2 />", "a=1; b=2; o={}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2, 'c': 3}) />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2}) c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA?withArgs({'a': 1}) b=2 c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA?withArgs({}) a=1 b=2 c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA a=1 b=2 c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA a=1 b=2 c=3 d=4 />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2, 'c': 3, 'd': 4}) />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2, 'c': 3, 'd': 4}) b=22 />", "a=1; b=22; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2, 'c': 3, 'd': 4}) b=22 e=5 />", "a=1; b=22; o={c=3, d=4, e=5}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2, 'c': 3, 'd': 4}) 11 22 />", "a=11; b=22; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgs({'a': 1, 'b': 2}) 11 22 33 />", "a=11; b=22; o=[33]");
    t.assert_error_contains(
        "<@mCA?withArgs({'a': 1, 'b': 2, 'c': 3}) 11 22 33 />",
        &["both named and positional", "catch-all"],
    );

    t.assert_output("<@mCAO?withArgs({'a': 1, 'b': 2}) />", "o={a=1, b=2}");
    t.assert_output("<@mCAO?withArgs({'a': 1}) b=2 />", "o={a=1, b=2}");
    t.assert_output("<@mCAO?withArgs({}) a=1 b=2 />", "o={a=1, b=2}");
    t.assert_output("<@mCAO a=1 b=2 />", "o={a=1, b=2}");

    t.assert_output("<@mCAO />", "o=[]");
    t.assert_output("<@mCAO?withArgs({}) />", "o={}");

    t.assert_output("<@m b=2 a=1 c=null />", "a=1; b=2; c=d3");
    t.add_to_data_model("cNull", hash(&[("c", None)]));
    t.assert_output("<@m?withArgs(cNull) b=2 a=1 />", "a=1; b=2; c=d3");
}

#[test]
fn test_nulls_with_macro_with_named_with_args() {
    let mut t = template_test();
    // Null-s in ?withArgs should behave similarly as if they were given directly as argument.
    t.assert_output("<@mCAO a=null b=null />", "o={a=null, b=null}");
    t.add_to_data_model("aNullBNull", hash(&[("a", None), ("b", None)]));
    t.assert_output("<@mCAO?withArgs(aNullBNull) />", "o={a=null, b=null}");

    t.assert_output("<@m?withArgs({'a': 11, 'b': 22, 'c': 33}) a=111 b=222 c=null />", "a=111; b=222; c=d3");
    t.assert_error_contains("<@m?withArgs({'a': 11, 'b': 22, 'c': 33}) a=111 b=null c=333 />", &["required", "\"b\""]);
    t.assert_output("<@mCAO?withArgs({'a': 1, 'b': 2}) a=null b=22 c=33 />", "o={a=null, b=22, c=33}");
}

#[test]
fn test_macro_with_positional_with_args() {
    let t = template_test();
    t.assert_output("<@m 1 2 />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgs([1, 2]) />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgs([1]) 2 />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgs([]) 1 2 />", "a=1; b=2; c=d3");
    t.assert_output("<@m 1 2 3 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgs([1, 2, 3]) />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgs([1, 2]) c=3 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgs([1, 2, 0]) c=3 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgs([1, 0, 3]) b=2 />", "a=1; b=2; c=3");

    t.assert_output("<@mCA 1 2 />", "a=1; b=2; o=[]");
    t.assert_output("<@mCA?withArgs([1, 2]) />", "a=1; b=2; o=[]");
    t.assert_output("<@mCA?withArgs([1]) 2 />", "a=1; b=2; o=[]");
    t.assert_output("<@mCA?withArgs([]) 1 2 />", "a=1; b=2; o=[]");
    t.assert_output("<@mCA 1 2 3 />", "a=1; b=2; o=[3]");
    t.assert_output("<@mCA?withArgs([1, 2, 3]) />", "a=1; b=2; o=[3]");
    t.assert_output("<@mCA?withArgs([1]) 2, 3 />", "a=1; b=2; o=[3]");
    t.assert_output("<@mCA?withArgs([1, 2]) 3 />", "a=1; b=2; o=[3]");
    t.assert_output("<@mCA?withArgs([1]) b=2 c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA?withArgs([]) a=1 b=2 c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA?withArgs([1, 2]) c=3 />", "a=1; b=2; o={c=3}");
    t.assert_output("<@mCA?withArgs([1, 0]) b=2 c=3 />", "a=1; b=2; o={c=3}");
    t.assert_error_contains("<@mCA?withArgs([1, 2, 3]) d=4 />", &["both named and positional", "catch-all"]);

    t.assert_output("<@mCAO?withArgs([1, 2]) />", "o=[1, 2]");
    t.assert_output("<@mCAO?withArgs([1]) 2 />", "o=[1, 2]");
    t.assert_output("<@mCAO 1, 2 />", "o=[1, 2]");

    t.assert_output("<@mCAO?withArgs([]) />", "o=[]");
}

#[test]
fn test_nulls_with_macro_with_positional_with_args() {
    let mut t = template_test();
    // Null-s in ?withArgs should behave similarly as if they were given directly as argument.
    t.assert_output("<@mCAO 1 null null 4 />", "o=[1, null, null, 4]");
    t.add_to_data_model("args", list(&[Some(1), None, None, Some(4)]));
    t.assert_output("<@mCAO?withArgs(args) />", "o=[1, null, null, 4]");
    t.assert_output("<@mCAO?withArgs(args) null 5 6 />", "o=[1, null, null, 4, null, 5, 6]");
}

#[test]
fn test_function() {
    let t = template_test();
    t.assert_output("${f(1, 2)}", "a=1; b=2; c=d3");
    t.assert_output("${f?withArgs([1, 2])()}", "a=1; b=2; c=d3");
    t.assert_output("${f?withArgs([1])(2)}", "a=1; b=2; c=d3");
    t.assert_output("${f?withArgs([])(1, 2)}", "a=1; b=2; c=d3");
    t.assert_output("${f(1, 2, 3)}", "a=1; b=2; c=3");
    t.assert_output("${f?withArgs([1, 2, 3])()}", "a=1; b=2; c=3");

    t.assert_output("${fCA(1, 2)}", "a=1; b=2; o=[]");
    t.assert_output("${fCA?withArgs([1, 2])()}", "a=1; b=2; o=[]");
    t.assert_output("${fCA?withArgs([1])(2)}", "a=1; b=2; o=[]");
    t.assert_output("${fCA?withArgs([])(1, 2)}", "a=1; b=2; o=[]");
    t.assert_output("${fCA(1, 2, 3)}", "a=1; b=2; o=[3]");
    t.assert_output("${fCA?withArgs([1, 2, 3])()}", "a=1; b=2; o=[3]");
    t.assert_output("${fCA?withArgs([1])(2, 3)}", "a=1; b=2; o=[3]");
    t.assert_output("${fCA?withArgs([1, 2])(3)}", "a=1; b=2; o=[3]");
    t.assert_output("${fCA?withArgs([])(1, 2, 3)}", "a=1; b=2; o=[3]");

    t.assert_output("${fCAO(1, 2)}", "o=[1, 2]");
    t.assert_output("${fCAO?withArgs([1, 2])()}", "o=[1, 2]");
    t.assert_output("${fCAO?withArgs([1])(2)}", "o=[1, 2]");
    t.assert_output("${fCAO?withArgs([])(1, 2)}", "o=[1, 2]");

    t.assert_error_contains("${f?withArgs({'a': 1, 'b': 2})}", &["function", "hash", "sequence", "?withArgs"]);
}

#[test]
fn test_nulls_with_function() {
    let mut t = template_test();
    // Null-s in ?withArgs should behave similarly as if they were given directly as argument.
    t.assert_output("${fCAO(1, null, null, 4)}", "o=[1, null, null, 4]");
    t.add_to_data_model("args", list(&[Some(1), None, None, Some(4)]));
    t.assert_output("${fCAO?withArgs(args)()}", "o=[1, null, null, 4]");
    t.assert_output("${fCAO?withArgs(args)(null, 5, 6)}", "o=[1, null, null, 4, null, 5, 6]");
}

#[test]
fn test_current_namespace_works() {
    let mut t = template_test();
    t.add_template(
        "ns1.ftl",
        concat!(
            "",
            "<#assign v = 'NS1'>",
            "<#macro m p>",
            "p=${p} ",
            "v=${v} ",
            "<#local v = 'L'>",
            "v=${v} ",
            "{<#nested p>} ",
            "v=${v}",
            "</#macro>"
        ),
    );
    t.assert_output(
        concat!(
            "",
            "<#import 'ns1.ftl' as ns1>",
            "<#assign v = 'NS0'>",
            "<@ns1.m 1; n>n=${n} v=${v}</@>; ",
            "<#assign m2 = ns1.m?withArgs([2])>",
            "<@m2; n>n=${n} v=${v}</@>"
        ),
        concat!("p=1 v=NS1 v=L {n=1 v=NS0} v=L; ", "p=2 v=NS1 v=L {n=2 v=NS0} v=L"),
    );
}

#[test]
fn test_arg_count_check() {
    let t = template_test();
    let macro_def = "<#macro m a b c>${a}, ${b}, ${c}</#macro>";

    // No error:
    t.assert_output(&[macro_def, "<@m 1 2 3 />"].concat(), "1, 2, 3");
    t.assert_output(&[macro_def, "<@m?with_args([1, 2, 3]) />"].concat(), "1, 2, 3");
    t.assert_output(&[macro_def, "<@m?with_args([1, 2]) 3 />"].concat(), "1, 2, 3");

    // Too many args:
    t.assert_error_contains(&[macro_def, "<@m 1 2 3 4 />"].concat(), &["accepts 3", "got 4"]);
    t.assert_error_contains(&[macro_def, "<@m?with_args([1, 2, 3, 4]) />"].concat(), &["accepts 3", "got 4"]);
    t.assert_error_contains(&[macro_def, "<@m?with_args([1, 2, 3]) 5 />"].concat(), &["accepts 3", "got 4"]);
    t.assert_error_contains(&[macro_def, "<@m?with_args([1]) 2 3 4 />"].concat(), &["accepts 3", "got 4"]);

    // Too few args:
    t.assert_error_contains(&[macro_def, "<@m 1 2 />"].concat(), &["\"c\"", "was not specified"]);
    t.assert_error_contains(&[macro_def, "<@m?with_args([1, 2]) />"].concat(), &["\"c\"", "was not specified"]);
    t.assert_error_contains(&[macro_def, "<@m?with_args([1]) 2 />"].concat(), &["\"c\"", "was not specified"]);
    t.assert_error_contains(&[macro_def, "<@m?with_args([]) 1 2 />"].concat(), &["\"c\"", "was not specified"]);
}

#[test]
fn test_defaults_then_catch_all() {
    let t = template_test();
    let macro_def = concat!("<#macro m a=1 b=2 c=3 o...>a=${a} b=${b} c=${c} ", print_o!(), "</#macro>");

    t.assert_output(&[macro_def, "<@m?withArgs([]) />"].concat(), "a=1 b=2 c=3 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11]) />"].concat(), "a=11 b=2 c=3 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22]) />"].concat(), "a=11 b=22 c=3 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22, 33]) />"].concat(), "a=11 b=22 c=33 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22, 33, 44]) />"].concat(), "a=11 b=22 c=33 o=[44]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22, 33, 44, 55]) />"].concat(), "a=11 b=22 c=33 o=[44, 55]");

    t.assert_output(&[macro_def, "<@m?withArgs([]) 11 />"].concat(), "a=11 b=2 c=3 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11]) 22 />"].concat(), "a=11 b=22 c=3 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22]) 33 />"].concat(), "a=11 b=22 c=33 o=[]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22, 33]) 44 />"].concat(), "a=11 b=22 c=33 o=[44]");
    t.assert_output(&[macro_def, "<@m?withArgs([11, 22, 33, 44]) 55 />"].concat(), "a=11 b=22 c=33 o=[44, 55]");

    t.assert_output(&[macro_def, "<@m?withArgs({}) />"].concat(), "a=1 b=2 c=3 o={}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22}) />"].concat(), "a=1 b=22 c=3 o={}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22, 'c':33}) />"].concat(), "a=1 b=22 c=33 o={}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22, 'c':33, 'd':55}) />"].concat(), "a=1 b=22 c=33 o={d=55}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22, 'd':55, 'e':66}) />"].concat(), "a=1 b=22 c=3 o={d=55, e=66}");

    t.assert_output(&[macro_def, "<@m?withArgs({}) b=22 />"].concat(), "a=1 b=22 c=3 o={}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22}) c=33 />"].concat(), "a=1 b=22 c=33 o={}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22, 'c':33}) d=55 />"].concat(), "a=1 b=22 c=33 o={d=55}");
    t.assert_output(&[macro_def, "<@m?withArgs({'b':22, 'd':55}) e=66 />"].concat(), "a=1 b=22 c=3 o={d=55, e=66}");
}

#[test]
fn test_method() {
    let mut t = template_test();
    t.add_to_data_model("obj", method_holder());

    t.assert_output("${obj.m3p(1, 2, 3)}", "1, 2, 3");
    t.assert_output("${obj.m3p?withArgs([1, 2, 3])()}", "1, 2, 3");
    t.assert_output("${obj.m3p?withArgs([1, 2])(3)}", "1, 2, 3");
    t.assert_output("${obj.m3p?withArgs([1])(2, 3)}", "1, 2, 3");
    t.assert_output("${obj.m3p?withArgs([])(1, 2, 3)}", "1, 2, 3");

    t.assert_output("${obj.m0p()}", "OK");
    t.assert_output("${obj.m0p?withArgs([])()}", "OK");

    t.assert_output("${obj.mVA(1, 2, 3, 4)}", "1, 2, o=[3, 4]");
    t.assert_output("${obj.mVA?withArgs([1, 2, 3, 4])()}", "1, 2, o=[3, 4]");
    t.assert_output("${obj.mVA?withArgs([1, 2, 3])(4)}", "1, 2, o=[3, 4]");
    t.assert_output("${obj.mVA?withArgs([1, 2])(3, 4)}", "1, 2, o=[3, 4]");
    t.assert_output("${obj.mVA?withArgs([1])(2, 3, 4)}", "1, 2, o=[3, 4]");
    t.assert_output("${obj.mVA?withArgs([])(1, 2, 3, 4)}", "1, 2, o=[3, 4]");

    t.assert_error_contains("${obj.mVA?withArgs({})}", &["hash", "sequence", "argument"]);

    t.assert_output("${obj.mNullable(null, 2, null)}", "null, 2, null");
    t.add_to_data_model("args", list(&[None, Some(2), None]));
    t.assert_output("${obj.mNullable?withArgs(args)()}", "null, 2, null");
}

#[test]
fn test_method_with_args_last() {
    let mut t = template_test();
    t.add_to_data_model("obj", method_holder());
    t.assert_output("${obj.m3p?withArgsLast([1, 2, 3])()}", "1, 2, 3");
    t.assert_output("${obj.m3p?withArgsLast([1, 2])(3)}", "3, 1, 2");
    t.assert_output("${obj.m3p?withArgsLast([1])(2, 3)}", "2, 3, 1");
    t.assert_output("${obj.m3p?withArgsLast([])(1, 2, 3)}", "1, 2, 3");

    t.add_to_data_model("args", list(&[None, Some(2)]));
    t.assert_output("${obj.mNullable?withArgsLast(args)(1)}", "1, null, 2");
}

#[test]
fn test_legacy_method() {
    let mut t = template_test();
    t.add_to_data_model("legacyMethod", Rc::new(LegacyMethodModel));
    t.number_format = Some("0.00".into());
    t.assert_output("${legacyMethod(1, '2')}", "[1.00, 2]");
    t.assert_output("${legacyMethod?withArgs([1, '2'])()}", "[1.00, 2]");
    t.assert_output("${legacyMethod?withArgs([1])('2')}", "[1.00, 2]");
    t.assert_output("${legacyMethod?withArgs([])(1, '2')}", "[1.00, 2]");
}

#[test]
fn test_template_directive_model() {
    let mut t = template_test();
    t.add_to_data_model("directive", Rc::new(TestTemplateDirectiveModel));

    t.assert_output("<@directive a=1 b=2 c=3; u, v>${u} ${v}</@>", "{a=1, b=2, c=3}{11 22}");
    t.assert_output("<@directive?withArgs({'a': 1, 'b': 2, 'c': 3}); u, v>${u} ${v}</@>", "{a=1, b=2, c=3}{11 22}");
    t.assert_output("<@directive?withArgs({'a': 1, 'b': 2}) c=3; u, v>${u} ${v}</@>", "{a=1, b=2, c=3}{11 22}");
    t.assert_output("<@directive?withArgs({'a': 1}) b=2 c=3; u, v>${u} ${v}</@>", "{a=1, b=2, c=3}{11 22}");
    t.assert_output("<@directive?withArgs({}) a=1 b=2 c=3; u, v>${u} ${v}</@>", "{a=1, b=2, c=3}{11 22}");

    t.assert_output("<@directive?withArgs({}); u, v>${u} ${v}</@>", "{}{11 22}");
    t.assert_output("<@directive?withArgs({'a': 1, 'b': 2}) b=22 c=3; u>${u}</@>", "{a=1, b=22, c=3}{11}");
    t.add_to_data_model("args", hash(&[("a", None), ("b", Some(2)), ("c", Some(3)), ("e", Some(6))]));
    t.assert_output("<@directive?withArgs(args) b=22 c=null d=55 />", "{a=null, b=22, c=null, e=6, d=55}{}");
}

#[test]
fn test_template_directive_model_with_args_last() {
    let mut t = template_test();
    t.add_to_data_model("directive", Rc::new(TestTemplateDirectiveModel));

    t.add_to_data_model(
        "args",
        hash(&[("a", None), ("b", Some(2)), ("c", Some(3)), ("e", Some(6)), ("f", Some(7)), ("g", None)]),
    );

    t.assert_output(
        "<@directive?withArgsLast(args) b=22 c=null d=55 />",
        "{b=22, c=null, d=55, a=null, e=6, f=7, g=null}{}",
    );

    t.assert_output("<@directive?withArgsLast({}) b=22 c=null d=55 />", "{b=22, c=null, d=55}{}");

    t.assert_output("<@directive?withArgsLast(args) />", "{a=null, b=2, c=3, e=6, f=7, g=null}{}");
}

#[test]
fn test_macro_with_args_last_named() {
    let t = template_test();
    t.assert_output("<@m?withArgsLast({'a': 1, 'b': 2}) />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgsLast({'b': 2}) a=1 />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgsLast({}) a=1 b=2 />", "a=1; b=2; c=d3");

    t.assert_output("<@m?withArgsLast({'a': 1, 'b': 2, 'c': 3}) />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast({'b': 2}) a=1 c=3 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast({'c': 3}) a=1 b=2 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast({}) a=1 b=2 c=3 />", "a=1; b=2; c=3");

    t.assert_output("<@m?withArgsLast({'b': 2}) 1 />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgsLast({'c': 3}) 1 2 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast({'b': 22, 'c': 3}) 1 2 />", "a=1; b=2; c=3");

    t.assert_output("<@mCA?withArgsLast({'a': 1, 'b': 2, 'c': 3, 'd': 4}) />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgsLast({'b': 2, 'c': 3, 'd': 4}) a=1 />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgsLast({'c': 3, 'd': 4}) a=1 b=2 />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgsLast({'d': 4}) a=1 b=2 c=3 />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgsLast({}) a=1 b=2 c=3 d=4 />", "a=1; b=2; o={c=3, d=4}");

    t.assert_output("<@mCA?withArgsLast({'a': 11}) 1 2 />", "a=1; b=2; o=[]");
    t.assert_output("<@mCA?withArgsLast({'a': 11, 'c': 3}) 1 2 />", "a=1; b=2; o={c=3}");
    t.assert_error_contains(
        "<@mCA?withArgsLast({'a': 11, 'c': 3}) 1 2 3 />",
        &["both named and positional", "catch-all"],
    );
    t.assert_output("<@mCA?withArgsLast({'a': 11, 'b': 22}) 1 2 3 />", "a=1; b=2; o=[3]");

    t.assert_output("<@mCAO?withArgsLast({'a': 1, 'b': 2}) />", "o={a=1, b=2}");
    t.assert_output("<@mCAO?withArgsLast({'b': 2}) a=1 />", "o={a=1, b=2}");
    t.assert_output("<@mCAO?withArgsLast({}) a=1 b=2 />", "o={a=1, b=2}");

    t.assert_output("<@mCAO?withArgsLast({}) />", "o={}");

    // Ordering of "real" args win:
    t.assert_output("<@mCA?withArgsLast({'c': 3, 'd': 4}) a=1 b=2 />", "a=1; b=2; o={c=3, d=4}");
    t.assert_output("<@mCA?withArgsLast({'c': 3, 'd': 4}) a=1 d=44 b=2 />", "a=1; b=2; o={d=44, c=3}");
}

#[test]
fn test_macro_with_args_last_named_null_args() {
    let mut t = template_test();
    t.assert_output("<@mCA?withArgsLast({'c': 3, 'd': 4}) a=1 d=null b=2 />", "a=1; b=2; o={d=null, c=3}");
    t.add_to_data_model("cAndDNull", hash(&[("c", Some(3)), ("d", None)]));
    t.assert_output("<@mCA?withArgsLast(cAndDNull) a=1 b=2 />", "a=1; b=2; o={c=3, d=null}");
    t.assert_output("<@mCA?withArgsLast(cAndDNull) a=1 d=null b=2 />", "a=1; b=2; o={d=null, c=3}");
}

#[test]
fn test_macro_with_args_last_positional() {
    let t = template_test();
    t.assert_output("<@m?withArgsLast([1, 2, 3]) />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast([2, 3]) 1 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast([3]) 1 2 />", "a=1; b=2; c=3");
    t.assert_output("<@m?withArgsLast([]) 1 2 3 />", "a=1; b=2; c=3");

    t.assert_output("<@m?withArgsLast([]) a=1 b=2 />", "a=1; b=2; c=d3");
    t.assert_error_contains("<@m?withArgsLast([3]) a=1 b=2 />", &["by name", "by position", "last"]);

    t.assert_output("<@m?withArgsLast([1, 2]) />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgsLast([2]) 1 />", "a=1; b=2; c=d3");
    t.assert_output("<@m?withArgsLast([]) 1 2 />", "a=1; b=2; c=d3");

    t.assert_output("<@mCA?withArgsLast([1, 2, 3, 4]) />", "a=1; b=2; o=[3, 4]");
    t.assert_output("<@mCA?withArgsLast([2, 3, 4]) 1 />", "a=1; b=2; o=[3, 4]");
    t.assert_output("<@mCA?withArgsLast([3, 4]) 1 2 />", "a=1; b=2; o=[3, 4]");
    t.assert_output("<@mCA?withArgsLast([4]) 1 2 3 />", "a=1; b=2; o=[3, 4]");
    t.assert_output("<@mCA?withArgsLast([]) 1 2 3 4 />", "a=1; b=2; o=[3, 4]");

    t.assert_output("<@mCAO?withArgsLast([1, 2, 3, 4]) />", "o=[1, 2, 3, 4]");
    t.assert_output("<@mCAO?withArgsLast([3, 4]) 1 2 />", "o=[1, 2, 3, 4]");
    t.assert_output("<@mCAO?withArgsLast([]) 1 2 3 4 />", "o=[1, 2, 3, 4]");

    t.assert_output("<@mCAO?withArgsLast([]) a=1 b=2 />", "o={a=1, b=2}");
    t.assert_error_contains("<@mCAO?withArgsLast([3]) a=1 b=2 />", &["by name", "by position", "last"]);

    t.assert_output("<@mCAO?withArgsLast([]) />", "o=[]");

    t.assert_error_contains("<@m?withArgsLast([0, 0, 0, 0]) />", &["3", "4", "parameter"]);
    t.assert_error_contains("<@m?withArgsLast([0, 0, 0]) 0 />", &["3", "4", "parameter"]);
    t.assert_error_contains("<@m?withArgsLast([]) 0 0 0 0 />", &["3", "4", "parameter"]);
}

#[test]
fn test_macro_with_args_last_positional_null_args() {
    let mut t = template_test();
    t.add_to_data_model("twoAndNull", list(&[Some(2), None]));

    t.assert_output("<@m?withArgsLast(twoAndNull) 1 />", "a=1; b=2; c=d3");
    t.assert_error_contains("<@m?withArgsLast([3]) null 2 />", &["\"a\"", "null"]);
    t.assert_output("<@m?withArgsLast([]) 1 2 null />", "a=1; b=2; c=d3");

    t.assert_output("<@mCAO?withArgsLast(twoAndNull) 1 />", "o=[1, 2, null]");
    t.assert_output("<@mCAO?withArgsLast([3]) null 2 />", "o=[null, 2, 3]");
}
