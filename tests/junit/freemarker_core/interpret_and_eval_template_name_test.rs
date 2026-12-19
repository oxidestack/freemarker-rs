//! `freemarker.core.InterpretAndEvalTemplateNameTest` (`test/core/InterpretAndEvalTemplateNameTest.java`): the
//! template names that `.current_template_name` and `.main_template_name` return, and relative `#include`
//! resolution, inside `?interpret`-ed and `?eval`-ed parts.
//!
//! Ported 2 of 2 upstream methods; 2 pass.
//! The inventory scoped the class to `testInterpret230` (`testInterpret2326` repeats it at incompatible_improvements
//! 2.3.26); both run the same shared body, so both are ported. Java's string concatenation is `[..].concat()`; the
//! `StringTemplateLoader` that each loop pass sets is the test's string templates, replaced name by name.

use crate::template_test::{TemplateTest, V_2_3_0, V_2_3_26};

#[test]
fn test_interpret230() {
    test_interpret(V_2_3_0);
}

#[test]
fn test_interpret2326() {
    test_interpret(V_2_3_26);
}

fn test_interpret(version: u32) {
    let mut t = TemplateTest::default();
    t.incompatible_improvements = version;

    for get_template_names in [
        "c=${.current_template_name}, m=${.main_template_name}",
        "c=${\".current_template_name\"?eval}, m=${\".main_template_name\"?eval}",
    ] {
        t.add_template("main.ftl", &[get_template_names, " ", "{<#include 'sub/t.ftl'>}"].concat());
        t.add_template(
            "sub/t.ftl",
            &[
                get_template_names,
                " ",
                "i{<@r'",
                get_template_names,
                " {<#include \"a.ftl\">'?interpret />}} ",
                "i{<@[r'",
                get_template_names,
                " {<#include \"a.ftl\">','named_interpreted']?interpret />}}",
            ]
            .concat(),
        );
        t.add_template("sub/a.ftl", &["In sub/a.ftl, ", get_template_names].concat());
        t.add_template("a.ftl", "In a.ftl");

        t.assert_output_for_named(
            "main.ftl",
            concat!(
                "c=main.ftl, m=main.ftl ",
                "{",
                "c=sub/t.ftl, m=main.ftl ",
                "i{c=sub/t.ftl->anonymous_interpreted, m=main.ftl {In sub/a.ftl, c=sub/a.ftl, m=main.ftl}} ",
                "i{c=sub/t.ftl->named_interpreted, m=main.ftl {In sub/a.ftl, c=sub/a.ftl, m=main.ftl}}",
                "}"
            ),
        );

        t.assert_output_for_named(
            "sub/t.ftl",
            concat!(
                "c=sub/t.ftl, m=sub/t.ftl ",
                "i{c=sub/t.ftl->anonymous_interpreted, m=sub/t.ftl {In sub/a.ftl, c=sub/a.ftl, m=sub/t.ftl}} ",
                "i{c=sub/t.ftl->named_interpreted, m=sub/t.ftl {In sub/a.ftl, c=sub/a.ftl, m=sub/t.ftl}}"
            ),
        );
    }
}
