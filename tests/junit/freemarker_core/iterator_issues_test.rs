//! `freemarker.core.IteratorIssuesTest` (`test/core/IteratorIssuesTest.java`): `?has_content` and `#list` on a
//! wrapped `java.util.Iterator`, which can be listed only once.
//!
//! Ported 4 of 10 upstream methods; 4 pass.
//! `getDOW230().wrap(it)` is [`wrap`] (a `SimpleCollection`); `getDOW2323().wrap(it)` makes a
//! `DefaultIteratorAdapter`, [`IteratorCollection::adapt`]. Not ported (object-wrapper): freemarker-rs has no
//! `BeansWrapper` (its `IteratorModel`, whose `?has_content` is the bean's emptiness):
//! `testHasContentAndListBW230`, `testHasContentAndListBW2323`, `testHasContentAndListBW2324`,
//! `testListAndHasContentBW230`, `testListAndHasContentBW2323`, `testListAndHasContentBW2324`.

use freemarker::beans::{IteratorCollection, JavaValue, wrap};
use freemarker::model::Model;

use crate::template_test::TemplateTest;

const FTL_HAS_CONTENT_AND_LIST: &str = "<#if it?hasContent><#list it as i>${i}</#list><#else>empty</#if>";
const OUT_HAS_CONTENT_AND_LIST_ABC: &str = "abc";
const OUT_HAS_CONTENT_AND_LIST_EMPTY: &str = "empty";

const FTL_LIST_AND_HAS_CONTENT: &str = "<#list it as i>${i}${it?hasContent?then('+', '-')}</#list>";

fn abc() -> Vec<JavaValue> {
    ["a", "b", "c"].iter().map(|s| JavaValue::String(s.to_string())).collect()
}

/// `getDOW230().wrap(getAbcIt())`.
fn dow230_abc_it() -> Model {
    wrap(JavaValue::Iterator(abc())).unwrap().unwrap()
}

/// `getDOW230().wrap(getEmptyIt())`.
fn dow230_empty_it() -> Model {
    wrap(JavaValue::Iterator(Vec::new())).unwrap().unwrap()
}

#[test]
fn test_has_content_and_list_dow230() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("it", dow230_abc_it());
    t.assert_output(FTL_HAS_CONTENT_AND_LIST, OUT_HAS_CONTENT_AND_LIST_ABC);

    t.add_to_data_model("it", dow230_empty_it());
    t.assert_output(FTL_HAS_CONTENT_AND_LIST, OUT_HAS_CONTENT_AND_LIST_EMPTY);
}

#[test]
fn test_list_and_has_content_dow230() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("it", dow230_abc_it());
    t.assert_error_contains(FTL_LIST_AND_HAS_CONTENT, &["can be listed only once"]);
}

#[test]
fn test_has_content_and_list_dow2323() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("it", IteratorCollection::adapt(abc()));
    t.assert_output(FTL_HAS_CONTENT_AND_LIST, OUT_HAS_CONTENT_AND_LIST_ABC);

    t.add_to_data_model("it", IteratorCollection::adapt(Vec::new()));
    t.assert_output(FTL_HAS_CONTENT_AND_LIST, OUT_HAS_CONTENT_AND_LIST_EMPTY);
}

#[test]
fn test_list_and_has_content_dow2323() {
    let mut t = TemplateTest::default();
    t.add_to_data_model("it", IteratorCollection::adapt(abc()));
    t.assert_error_contains(FTL_LIST_AND_HAS_CONTENT, &["can be listed only once"]);
}
