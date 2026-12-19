//! `freemarker.core.EndTagSyntaxTest` (`test/core/EndTagSyntaxTest.java`): `</@>` and `</@name>` end tags, also
//! after `?withArgs`, and the error for an end tag that names another callee.
//!
//! Ported 2 of 2 upstream methods; 2 pass.
//! The class runs at incompatible_improvements 2.3.29 with `common.ftl` auto-included (`setup()`).

use crate::template_test::{TemplateTest, V_2_3_29};

/// `createConfiguration()` and `setup()`.
fn template_test() -> TemplateTest {
    let mut t = TemplateTest::new(V_2_3_29);
    t.add_template("common.ftl", concat!("<#macro m a=1>${a}[<#nested />]</#macro>", "<#assign ns={'m':m}>"));
    t.auto_includes.push("common.ftl".into());
    t
}

#[test]
fn test_simple() {
    let t = template_test();
    t.assert_output("<@m>nested</@>", "1[nested]");
    t.assert_output("<@m a=2>nested</@>", "2[nested]");

    t.assert_output("<@ns.m>nested</@ns.m>", "1[nested]");
    t.assert_output("<@ns.m a=2>nested</@ns.m>", "2[nested]");

    t.assert_output("<@m>nested</@m>", "1[nested]");
    t.assert_output("<@m a=2>nested</@m>", "2[nested]");

    t.assert_output("<@ns.m>nested</@ns.m>", "1[nested]");
    t.assert_output("<@ns.m a=2>nested</@ns.m>", "2[nested]");

    t.assert_error_contains("<@ns.m a=2>nested</@m>", &["</@ns.m>"]);
    t.assert_error_contains("<@m a=2>nested</@n>", &["</@m>"]);
}

#[test]
fn test_with_args() {
    let t = template_test();
    t.assert_output("<@m?withArgs({})>nested</@m>", "1[nested]");
    t.assert_output("<@m?withArgs({}) a=2>nested</@m>", "2[nested]");

    t.assert_output("<@ns.m?withArgs({})>nested</@ns.m>", "1[nested]");
    t.assert_output("<@ns.m?withArgs({}) a=2>nested</@ns.m>", "2[nested]");

    t.assert_error_contains("<@ns.m?withArgs({})>nested</@m>", &["</@ns.m>"]);
    t.assert_error_contains("<@m?withArgs({})>nested</@n>", &["</@m>"]);
}
