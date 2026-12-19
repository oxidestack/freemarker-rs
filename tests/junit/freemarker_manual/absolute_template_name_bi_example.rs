//! `freemarker.manual.AbsoluteTemplateNameBIExample` (`test/manual/AbsoluteTemplateNameBIExample.java`, an
//! `ExamplesTest`): the manual's `?absolute_template_name` example, a `smileyInclude` macro that resolves a relative
//! name against `.caller_template_name` and includes it with `.get_optional_template`. The templates
//! (`dir/AbsoluteTemplateNameBIExample-main.ftl` and the ones it includes) and the expected output (`.out`) are read
//! unmodified from `upstream/src/test/resources/freemarker/manual/`. Upstream's build never runs it (not a `*Test`
//! class).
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
fn test() {
    template_test().assert_output_for_named_resource("dir/AbsoluteTemplateNameBIExample-main.ftl");
}
