//! `freemarker.core.LamdaAndEscapeTest` (`test/core/LamdaAndEscapeTest.java`): `#escape`'s placeholder substitution
//! against lambda parameters.
//!
//! Ported 2 of 2 upstream methods; 2 pass.

use crate::template_test::TemplateTest;

#[test]
fn test_substitution_in_lambda_lho() {
    let t = TemplateTest::default();
    t.assert_error_contains(
        "<#escape myPlaceholder as ['a', 'b', 'c']?map(myPlaceholder -> 'x')>${'X'}</#escape>",
        &["myPlaceholder", "lambda"],
    );
}

#[test]
fn test_substitution_in_lambda_rho() {
    let t = TemplateTest::default();
    t.assert_output(
        concat!("<#escape x as ['a', 'b', 'c']?map(it -> it + x)?join(', ')>", "${'X'}", "</#escape>"),
        "aX, bX, cX",
    );
}
