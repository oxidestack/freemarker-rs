//! `freemarker.core.ListErrorsTest` (`test/core/ListErrorsTest.java`): `#list`, `#items`, `#sep` and the loop variable
//! built-ins, valid and misplaced, at incompatible_improvements 2.3.0.
//!
//! Ported 9 of 9 upstream methods; 9 pass.
//! `testNonEx2NonStringKey` (the inventory had it out, needing Java's `Listables.NonEx2MapAdapter`) builds that model
//! directly: [`NonEx2MapAdapter`], a `TemplateHashModelEx` that is not a `TemplateHashModelEx2`, over the map
//! `{"k1": "v1", 2: "v2"}` (an `ImmutableMap`, so in insertion order), its keys wrapped by `DefaultObjectWrapper`.

use std::rc::Rc;

use freemarker::model::{HashModel, Model, ModelResult, SimpleNumber, SimpleScalar, TemplateModel};
use freemarker::number::Number;

use crate::template_test::TemplateTest;

#[test]
fn test_valid() {
    let t = TemplateTest::default();
    t.assert_output("<#list 1..2 as x><#list 3..4>${x}:<#items as x>${x}</#items></#list>;</#list>", "1:34;2:34;");
    t.assert_output("<#list [] as x>${x}<#else><#list 1..2 as x>${x}<#sep>, </#list></#list>", "1, 2");
    t.assert_output(
        &[
            "<#macro m>[<#nested 3>]</#macro>",
            "<#list 1..2 as x>",
            "${x}@${x?index}",
            "<@m ; x>",
            "${x},",
            "<#list 4..4 as x>${x}@${x?index}</#list>",
            "</@>",
            "${x}@${x?index}; ",
            "</#list>",
        ]
        .concat(),
        "1@0[3,4@0]1@0; 2@1[3,4@0]2@1; ",
    );
}

#[test]
fn string_interpolation_bug_fix_test() {
    TemplateTest::default().assert_output("<#list 1..3 as x>${'${x?index}'}</#list>", "012");
}

#[test]
fn test_invalid_items_parse_time() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#items as x>${x}</#items>", &["#items", "must be inside", "#list"]);
    t.assert_error_contains(
        "<#list xs><#macro m><#items as x></#items></#macro></#list>",
        &["#items", "must be inside", "#list"],
    );
    t.assert_error_contains(
        "<#list xs><#forEach x in xs><#items as x></#items></#forEach></#list>",
        &["#forEach", "doesn't support", "#items"],
    );
    t.assert_error_contains(
        "<#list xs as x><#items as x>${x}</#items></#list>",
        &["#list", "must not have", "#items", "as loopVar"],
    );
    t.assert_error_contains(
        "<#list xs><#list xs as x><#items as x>${x}</#items></#list></#list>",
        &["#list", "must not have", "#items", "as loopVar"],
    );
    t.assert_error_contains("<#list xs></#list>", &["#list", "must have", "#items", "as loopVar"]);
    t.assert_error_contains(
        "<#forEach x in xs><#items as x></#items></#forEach>",
        &["#forEach", "doesn't support", "#items"],
    );
    t.assert_error_contains(
        "<#list xs><#forEach x in xs><#items as x></#items></#forEach></#list>",
        &["#forEach", "doesn't support", "#items"],
    );
}

#[test]
fn test_invalid_sep_parse_time() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#sep>, </#sep>", &["#sep", "must be inside", "#list", "#foreach"]);
    t.assert_error_contains("<#sep>, ", &["#sep", "must be inside", "#list", "#foreach"]);
    t.assert_error_contains("<#list xs as x><#else><#sep>, </#list>", &["#sep", "must be inside", "#list", "#foreach"]);
    t.assert_error_contains(
        "<#list xs as x><#macro m><#sep>, </#macro></#list>",
        &["#sep", "must be inside", "#list", "#foreach"],
    );
}

#[test]
fn test_invalid_items_runtime() {
    let t = TemplateTest::default();
    t.assert_error_contains(
        "<#list 1..1><#items as x></#items><#items as x></#items></#list>",
        &["#items", "already entered earlier"],
    );
    t.assert_error_contains(
        "<#list 1..1><#items as x><#items as y>${x}/${y}</#items></#items></#list>",
        &["#items", "Can't nest #items into each other"],
    );
}

#[test]
fn test_invalid_loop_var_builtin_lho() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#list foos>${foo?index}</#list>", &["?index", "foo", "no loop variable"]);
    t.assert_error_contains("<#list foos as foo></#list>${foo?index}", &["?index", "foo", "no loop variable"]);
    t.assert_error_contains(
        "<#list foos as foo><#macro m>${foo?index}</#macro></#list>",
        &["?index", "foo", "no loop variable"],
    );
    t.assert_error_contains(
        "<#list foos as foo><#function f>${foo?index}</#function></#list>",
        &["?index", "foo", "no loop variable"],
    );
    t.assert_error_contains("<#list xs as x>${foo?index}</#list>", &["?index", "foo", "no loop variable"]);
    t.assert_error_contains(
        "<#list foos as foo><@m; foo>${foo?index}</@></#list>",
        &["?index", "foo", "user defined directive"],
    );
    t.assert_error_contains(
        "<#list foos as foo><@m; foo><@m; foo>${foo?index}</@></@></#list>",
        &["?index", "foo", "user defined directive"],
    );
    t.assert_error_contains(
        &["<#list foos as foo><@m; foo>", "<#list foos as foo><@m; foo>${foo?index}</@></#list>", "</@></#list>"]
            .concat(),
        &["?index", "foo", "user defined directive"],
    );
}

#[test]
fn test_key_value_same_name() {
    TemplateTest::default().assert_error_contains("<#list {} as foo, foo></#list>", &["key", "value", "both", "foo"]);
}

#[test]
fn test_collection_versus_hash() {
    let t = TemplateTest::default();
    t.assert_error_contains("<#list {} as i></#list>", &["as k, v"]);
    t.assert_error_contains("<#list [] as k, v></#list>", &["only one loop variable"]);
}

/// `Listables.NonEx2MapAdapter`: a `TemplateHashModelEx` (not `Ex2`) over a Java map, keys and values wrapped.
struct NonEx2MapAdapter(Vec<(Model, Model)>);

impl TemplateModel for NonEx2MapAdapter {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.Listables$NonEx2MapAdapter"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for NonEx2MapAdapter {
    /// `wrap(map.get(key))`: only a `String` key is found by a string.
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(self
            .0
            .iter()
            .find(|(k, _)| k.as_scalar().is_some_and(|s| s.get_as_string().ok().flatten().as_deref() == Some(key)))
            .map(|(_, v)| v.clone()))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.0.is_empty())
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(self.0.iter().map(|(k, _)| k.clone()).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(self.0.iter().map(|(_, v)| Some(v.clone())).collect()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.0.len()))
    }
}

#[test]
fn test_non_ex2_non_string_key() {
    let mut t = TemplateTest::default();
    let m = NonEx2MapAdapter(vec![
        (SimpleScalar::model("k1"), SimpleScalar::model("v1")),
        (SimpleNumber::model(Number::Int(2)), SimpleScalar::model("v2")),
    ]);
    t.add_to_data_model("m", Rc::new(m));
    t.assert_output("<#list m?keys as k>${k};</#list>", "k1;2;");
    t.assert_error_contains("<#list m as k, v></#list>", &["string", "number", ".TemplateHashModelEx2"]);
}
