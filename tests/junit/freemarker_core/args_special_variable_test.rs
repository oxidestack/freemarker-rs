//! `freemarker.core.ArgsSpecialVariableTest` (`test/core/ArgsSpecialVariableTest.java`): `.args` in macros and
//! functions (defaults, multi-pass defaults, catch-all parameters) and outside them.
//!
//! Ported 11 of 11 upstream methods; 11 pass.
//! Java's `macroDef + "..."` string concatenation is `[macro_def, "..."].concat()`.

use crate::template_test::TemplateTest;

#[test]
fn macro_simple_test() {
    let t = TemplateTest::default();
    let macro_def = "<#macro m a b><#list .args as k, v>${k}=${v}<#sep>, </#list></#macro>";
    let expected_output = "a=11, b=22";
    t.assert_output(&[macro_def, "<@m a=11 b=22 />"].concat(), expected_output);
    t.assert_output(&[macro_def, "<@m 11 22 />"].concat(), expected_output);
}

#[test]
fn macro_zero_args_test() {
    let t = TemplateTest::default();
    t.assert_output("<#macro m>${.args?size}</#macro><@m />", "0");
    t.assert_output("<#macro m others...>${.args?size}</#macro><@m />", "0");
}

#[test]
fn macro_with_defaults_test() {
    let t = TemplateTest::default();
    let macro_def = "<#macro m a b c=3><#list .args as k, v>${k}=${v}<#sep>, </#list></#macro>";
    let expected_output = concat!("", "a=11, b=22, c=33; ", "a=11, b=22, c=3");
    t.assert_output(&[macro_def, "<@m a=11 b=22 c=33 />; ", "<@m a=11 b=22 />"].concat(), expected_output);
    t.assert_output(&[macro_def, "<@m 11 22 33 />; ", "<@m 11 22 />"].concat(), expected_output);
}

#[test]
fn macro_with_multi_pass_defaults_test() {
    let t = TemplateTest::default();
    let macro_def = "<#macro m a=c b=c c=b><#list .args as k, v>${k}=${v}<#sep>, </#list></#macro>";
    let expected_output =
        concat!("", "a=33, b=33, c=33; ", "a=22, b=22, c=22; ", "a=11, b=33, c=33; ", "a=11, b=22, c=22");
    t.assert_output(
        &[macro_def, "<@m c=33 />; ", "<@m b=22 />; ", "<@m a=11 c=33 />; ", "<@m a=11 b=22 />"].concat(),
        expected_output,
    );
    t.assert_output(
        &[
            macro_def,
            "<@m null, null, 33 />; ",
            "<@m null, 22, null />; ",
            "<@m 11, null, 33 />; ",
            "<@m 11, 22, null />",
        ]
        .concat(),
        expected_output,
    );
}

#[test]
fn macro_with_catch_all_test() {
    let t = TemplateTest::default();
    let macro_def = "<#macro m a b=2 others...><#list .args as k, v>${k}=${v}<#sep>, </#list></#macro>";
    t.assert_output(
        &[macro_def, "<@m a=11 b=22 c=33 d=44 />; ", "<@m a=11 b=22 />; ", "<@m a=11 />; ", "<@m a=11 c=33 />"]
            .concat(),
        concat!("a=11, b=22, c=33, d=44; ", "a=11, b=22; ", "a=11, b=2; ", "a=11, b=2, c=33"),
    );

    t.assert_output(&[macro_def, "<@m 1, 2 />"].concat(), "a=1, b=2");
    t.assert_error_contains(&[macro_def, "<@m 1, 2, 3 />"].concat(), &[".args", "catch-all"]);
}

#[test]
fn function_simple_test() {
    let t = TemplateTest::default();
    let function_def = "<#function f a b><#return .args?join(', ')></#function>";
    let expected_output = "11, 22";
    t.assert_output(&[function_def, "${f(11, 22)}"].concat(), expected_output);
}

#[test]
fn function_zero_args_test() {
    let t = TemplateTest::default();
    t.assert_output("<#function f><#return .args?size></#function>${f()}", "0");
    t.assert_output("<#function f others...><#return .args?size></#function>${f()}", "0");
}

#[test]
fn function_with_defaults_test() {
    let t = TemplateTest::default();
    let function_def = "<#function f a b c=3><#return .args?join(', ')></#function>";
    let expected_output = concat!("", "11, 22, 33; ", "11, 22, 3");
    t.assert_output(&[function_def, "${f(11, 22, 33)}; ", "${f(11, 22)}"].concat(), expected_output);
}

#[test]
fn function_with_multi_pass_defaults_test() {
    let t = TemplateTest::default();
    let function_def = "<#function f a=c b=c c=b><#return .args?join(', ')></#function>";
    t.assert_output(
        &[function_def, "${f(null, null, 33)}; ", "${f(null, 22)}; ", "${f(11, null, 33)}; ", "${f(11, 22)}"].concat(),
        concat!("33, 33, 33; ", "22, 22, 22; ", "11, 33, 33; ", "11, 22, 22"),
    );
    t.assert_output(
        &[function_def, "${f(11, 22)}; ", "${f(11, 22, 33)}"].concat(),
        concat!("11, 22, 22; ", "11, 22, 33"),
    );
}

#[test]
fn function_with_catch_all_test() {
    let t = TemplateTest::default();
    t.assert_output(
        concat!(
            "",
            "<#function f a b=2 others...><#return .args?join(', ')></#function>",
            "${f(11, 22, 33, 44)}; ",
            "${f(11, 22)}; ",
            "${f(11)}; ",
            "${f(11, null, 33)}"
        ),
        concat!("11, 22, 33, 44; ", "11, 22; ", "11, 2; ", "11, 2, 33"),
    );
}

#[test]
fn used_in_wrong_context_test() {
    let t = TemplateTest::default();
    t.assert_error_contains("${.args}", &["args", "macro", "function"]);
    t.assert_error_contains("<#macro m>${'.args'?eval}</#macro><@m />", &["args", "macro", "function"]);
}
