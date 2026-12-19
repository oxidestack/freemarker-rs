//! `freemarker.core.LambdaParsingTest` (`test/core/LambdaParsingTest.java`): the precedence of the lambda operator
//! inside a `?filter` argument.
//!
//! Ported 1 of 1 upstream methods; 1 passes.

use crate::template_test::TemplateTest;

#[test]
fn test_precedence() {
    let t = TemplateTest::default();
    t.assert_output("${[1, 2, 3]?filter(it -> it == 1 || it == 3)?join(', ')}", "1, 3");
}
