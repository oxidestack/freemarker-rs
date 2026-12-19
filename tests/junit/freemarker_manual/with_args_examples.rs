//! `freemarker.manual.WithArgsExamples` (`test/manual/WithArgsExamples.java`, an `ExamplesTest`): the manual's
//! `?with_args` example `WithArgsExamples-usingWithArgsSpecialVariable.ftl` and its expected output (`.out`), read unmodified from
//! `upstream/src/test/resources/freemarker/manual/`. Upstream's build never runs it (not a `*Test` class).
//!
//! Ported 1 of 1 upstream methods; 1 passes.
//! `ExamplesTest`'s configuration: incompatible_improvements = the FreeMarker version (2.3.32), a
//! `MultiTemplateLoader` of a `StringTemplateLoader` and the class's resources.

use crate::template_test::{TemplateTest, V_2_3_32};

/// `ExamplesTest.createConfiguration()`.
fn template_test() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_32);
    t.class_resources = Some(crate::common::root().join("upstream/src/test/resources/freemarker/manual"));
    t
}

#[test]
fn using_with_args_special_variable() {
    template_test().assert_output_for_named_resource("WithArgsExamples-usingWithArgsSpecialVariable.ftl");
}
