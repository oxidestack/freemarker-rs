//! `freemarker.core.EvalJsonBuiltInTest` (`test/core/EvalJsonBuiltInTest.java`): `?eval_json`.
//!
//! Ported 1 of 1 upstream methods; 1 passes.

use crate::template_test::TemplateTest;

#[test]
fn test() {
    let t = TemplateTest::default();
    t.assert_output("${'1'?eval_json}", "1");
    t.assert_output("${'1'?evalJson}", "1");

    t.assert_output("${'null'?evalJson!'-'}", "-");

    t.assert_output(
        "<#list '{\"a\": 1e2, \"b\": null}'?evalJson as k, v>${k}=${v!'NULL'}<#sep>, </#list>",
        "a=100, b=NULL",
    );
}
