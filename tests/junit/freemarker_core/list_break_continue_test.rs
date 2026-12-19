//! `freemarker.core.ListBreakContinueTest` (`test/core/ListBreakContinueTest.java`): `#break` and `#continue` in
//! `#list` over a sequence, a collection, and a hash with and without key-value-pair iteration.
//!
//! Ported 2 of 2 upstream methods; 2 pass.
//! Upstream wraps Guava collections with a `DefaultObjectWrapper` 2.3.27 whose `forceLegacyNonListCollections` is
//! off: an `ImmutableList` becomes a sequence, an `ImmutableSet` a `TemplateCollectionModel` that is not a sequence
//! (`DefaultNonListCollectionAdapter`), an `ImmutableMap` a `TemplateHashModelEx2` (`DefaultMapAdapter`), and
//! `NonEx2Hash` hides the Ex2 part. The test builds those four model shapes directly: [`SimpleSequence`], [`Set`],
//! [`Ex2Hash`] and [`SimpleHash`] (a `TemplateHashModelEx` only).

use std::rc::Rc;

use freemarker::model::{
    CollectionModel, HashModel, Model, ModelResult, SimpleHash, SimpleNumber, SimpleScalar, SimpleSequence,
    TemplateModel,
};

use crate::template_test::TemplateTest;

/// A `TemplateCollectionModel` that is not a `TemplateSequenceModel` (`DefaultNonListCollectionAdapter`).
struct Set(Vec<Option<Model>>);

impl TemplateModel for Set {
    fn class_name(&self) -> &str {
        "freemarker.template.DefaultNonListCollectionAdapter"
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl CollectionModel for Set {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(self.0.clone())
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.0.len()))
    }
}

/// A `TemplateHashModelEx2` (`DefaultMapAdapter`).
struct Ex2Hash(SimpleHash);

impl TemplateModel for Ex2Hash {
    fn class_name(&self) -> &str {
        "freemarker.template.DefaultMapAdapter"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for Ex2Hash {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        self.0.get(key)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        self.0.is_empty()
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        self.0.keys()
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        self.0.values()
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        self.0.size()
    }
    fn key_value_pairs(&self) -> Option<ModelResult<Vec<(Option<Model>, Option<Model>)>>> {
        let m = self.0.map.borrow();
        Some(Ok(m.iter().map(|(k, v)| (Some(SimpleScalar::model(k.clone())), v.clone())).collect()))
    }
}

fn one_to_five() -> Vec<Option<Model>> {
    (1..=5).map(|i| Some(SimpleNumber::model(i))).collect()
}

fn a_to_e() -> SimpleHash {
    SimpleHash::from_entries(
        ["a", "b", "c", "d", "e"].iter().zip(1..=5).map(|(k, v)| (k.to_string(), SimpleNumber::model(v))),
    )
}

#[test]
fn test_non_hash() {
    test_non_hash_of(SimpleSequence::model(one_to_five())); // Listing a TemplateSequenceModel
    test_non_hash_of(Rc::new(Set(one_to_five()))); // Listing a TemplateCollectionModel
}

fn test_non_hash_of(listed: Model) {
    let mut t = TemplateTest::default();
    t.add_to_data_model("listed", listed);
    t.assert_output(
        "<#list listed as i>B(${i}) <#if i == 3>Break!<#break></#if>A(${i})<#sep>, </#list>",
        "B(1) A(1), B(2) A(2), B(3) Break!",
    );
    t.assert_output(
        "<#list listed as i>B(${i}) <#if i == 3>Continue! <#continue></#if>A(${i})<#sep>, </#list>",
        "B(1) A(1), B(2) A(2), B(3) Continue! B(4) A(4), B(5) A(5)",
    );
}

#[test]
fn test_hash() {
    test_hash_of(Rc::new(Ex2Hash(a_to_e()))); // Listing a TemplateHashModelEx2
    test_hash_of(Rc::new(a_to_e())); // Listing a TemplateHashModelEx (non-Ex2)
}

fn test_hash_of(listed: Model) {
    let mut t = TemplateTest::default();
    t.add_to_data_model("listed", listed);
    t.assert_output(
        "<#list listed as k, v>B(${k}=${v}) <#if k == 'c'>Break!<#break></#if>A(${k}=${v})<#sep>, </#list>",
        "B(a=1) A(a=1), B(b=2) A(b=2), B(c=3) Break!",
    );
    t.assert_output(
        "<#list listed as k, v>B(${k}=${v}) <#if k == 'c'>Continue! <#continue></#if>A(${k}=${v})<#sep>, </#list>",
        "B(a=1) A(a=1), B(b=2) A(b=2), B(c=3) Continue! B(d=4) A(d=4), B(e=5) A(e=5)",
    );
}
