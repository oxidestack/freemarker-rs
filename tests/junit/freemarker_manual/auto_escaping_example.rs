//! `freemarker.manual.AutoEscapingExample` (`test/manual/AutoEscapingExample.java`, an `ExamplesTest`): the
//! manual's auto-escaping examples, each a template under `upstream/src/test/resources/freemarker/manual/` and its
//! expected output (`<name>.out`), both read unmodified. Upstream's build never runs it (not a `*Test` class).
//!
//! Ported 8 of 8 upstream methods; 8 pass.
//! `ExamplesTest`'s configuration: incompatible_improvements = the FreeMarker version (2.3.32), a
//! `MultiTemplateLoader` of a `StringTemplateLoader` and the class's resources. `.ftlh` names select HTML (standard
//! file extensions, on from 2.3.24); the asserted escaping doesn't depend on incompatible_improvements (Keycloak's
//! `*.ftl` templates are HTML at 2.3.0).

use crate::template_test::{TemplateTest, V_2_3_32};

/// `ExamplesTest.createConfiguration()`.
fn template_test() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_32);
    t.class_resources = Some(crate::common::root().join("upstream/src/test/resources/freemarker/manual"));
    t
}

#[test]
fn test_info_box() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-infoBox.ftlh");
}

#[test]
fn test_capture() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-capture.ftlh");
}

#[test]
fn test_markup() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-markup.ftlh");
}

#[test]
fn test_convert() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-convert.ftlh");
}

#[test]
fn test_convert2() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-convert2.ftl");
}

#[test]
fn test_string_literal() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-stringLiteral.ftlh");
}

#[test]
fn test_string_literal2() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-stringLiteral2.ftlh");
}

#[test]
fn test_string_concat() {
    template_test().assert_output_for_named_resource("AutoEscapingExample-stringConcat.ftlh");
}
