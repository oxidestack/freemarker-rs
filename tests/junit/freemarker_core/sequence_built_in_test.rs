//! `freemarker.core.SequenceBuiltInTest` (`test/core/SequenceBuiltInTest.java`): `?sequence` on a plain collection,
//! an extended collection and a sequence (an infinite one at incompatible_improvements 2.3.23).
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! `DefaultIterableAdapter.adapt` and `DefaultNonListCollectionAdapter.adapt` are [`DefaultIterableAdapter::adapt`] and
//! [`DefaultNonListCollectionAdapter::adapt`]; `instanceOf(TemplateSequenceModel)` is `as_sequence()` answering, and
//! `instanceOf(TemplateCollectionModelEx)` is `as_collection()` answering with a size.

use freemarker::beans::{DefaultIterableAdapter, DefaultNonListCollectionAdapter, JavaValue};
use freemarker::model::Model;

use crate::template_test::{TemplateTest, V_2_3_23};

fn a_b() -> Vec<JavaValue> {
    vec![JavaValue::String("a".into()), JavaValue::String("b".into())]
}

fn is_collection_ex(m: &Model) -> bool {
    m.as_collection().is_some_and(|c| c.size().is_some())
}

#[test]
fn test_with_collection() {
    let mut t = TemplateTest::default();
    let xs = DefaultIterableAdapter::adapt(a_b());
    assert!(!is_collection_ex(&xs));
    assert!(xs.as_sequence().is_none());
    t.add_to_data_model("xs", xs);

    let e = t.get_output("${xs[1]}").expect_err("fail()");
    assert!(e.message.contains("?sequence"), "{}", e.message); // Contains tip to use ?sequence
    t.assert_output("${xs?sequence[1]}", "b");

    let e = t.get_output("${xs?size}").expect_err("fail()");
    assert!(e.message.contains("?sequence"), "{}", e.message); // Contains tip to use ?sequence
    t.assert_output("${xs?sequence?size}", "2");
}

#[test]
fn test_with_collection_ex() {
    let mut t = TemplateTest::default();
    let xs = DefaultNonListCollectionAdapter::adapt(a_b());
    assert!(xs.as_sequence().is_none());
    assert!(is_collection_ex(&xs));
    t.add_to_data_model("xs", xs);

    let e = t.get_output("${xs[1]}").expect_err("fail()");
    assert!(e.message.contains("?sequence"), "{}", e.message); // Contains tip to use ?sequence
    t.assert_output("${xs?sequence[1]}", "b");

    t.assert_output("${xs?size}", "2"); // No need for ?sequence
}

#[test]
fn test_with_sequence() {
    let mut t = TemplateTest::default();
    t.assert_output("${[11, 12]?sequence[1]}", "12");

    t.incompatible_improvements = V_2_3_23;
    // As it returns the sequence as is, it works with an infinite sequence:
    t.assert_output("${(11..)?sequence[1]}", "12");
}
