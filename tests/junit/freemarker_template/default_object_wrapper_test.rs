//! `freemarker.template.DefaultObjectWrapperTest` (`test/template/DefaultObjectWrapperTest.java`): what
//! `DefaultObjectWrapper` at incompatible_improvements 2.3.0 (`OW0`, Keycloak's) makes of Java collections, maps and
//! iterators. `ow.wrap(x)` is [`beans::wrap`], `ow.unwrap(m)` is [`beans::unwrap`]; Java collections are
//! [`JavaValue`]s (`TreeSet`/`ImmutableList` iteration order is the order of the items given).
//!
//! Ported 3 of 24 upstream methods; 3 pass. In each, only the `OW0` (2.3.0) rows or the rows that do not depend on
//! incompatible_improvements:
//! - `testIteratorWrapping`: the `OW0` call (`OW22`'s `DefaultIteratorAdapter` is 2.3.22+). freemarker-rs models a
//!   collection's listing as one call ([`CollectionModel::items`]) rather than a `TemplateModelIterator`, so
//!   `itIt.hasNext()/next()` over `a, b, c` is the first listing, the `"no more"` `next()` past the end has no
//!   counterpart (left out), and `itIt2.hasNext()` / `itIt3.hasNext()` are the second and third listings, which fail
//!   with "can be listed only once" as upstream's do.
//! - `testCharKeyFallback`: the `OW0` iteration of its loop over `OW0, OW22` (both wrap a `Map` into `SimpleHash` the
//!   same way). Upstream's `try { get } catch` on the `TreeMap<Character, _>` has no `fail()`; FreeMarker 2.3.32 does
//!   throw there (`SimpleHash.get`, `main:template/SimpleHash.java:217`, `TreeMap.get` comparing a `String` key with a
//!   `Character`), so the port expects the error.
//! - `testLegacyNonListCollectionWrapping`: upstream wraps with `OW22`; a non-`List` collection becomes a
//!   `SimpleSequence` at 2.3.0 just the same (`DefaultObjectWrapper.wrap`, `forceLegacyNonListCollections`), which is
//!   what is ported.
//!
//! Not ported (inventory §4, object-wrapper: DOW >= 2.3.22 adapters, `iterable_support`, builder and
//! incompatible_improvements breakpoints, DOM/Jython wrapping): `testIncompatibleImprovementsVersionBreakPoints`,
//! `testIncompatibleImprovementsVersionOutOfBounds`, `testBuilder`, `testConstructors`, `testCustomization`,
//! `testRoundtripping`, `testMapAdapter`, `testListAdapter`, `testArrayAdapterTypes`, `testArrayAdapters`,
//! `testCollectionAdapterBasics`, `testCollectionAdapterOutOfBounds`, `testCollectionAdapterAndNulls`,
//! `testIteratorApiSupport`, `testIterableSupport`, `testNoEnumerationAdapter`, `testEnumerationAdapter`,
//! `testCanWrapDOM`, `testDisabledDOMNodeWrapping`, `testDisabledJythonWrapping`, `testPreferIndexedReadMethodAndIcI`.

use std::cell::RefCell;
use std::rc::Rc;

use freemarker::beans::{self, Bean, JClass, JavaValue};
use freemarker::model::Model;
use freemarker::number::Number;

fn s(v: &str) -> JavaValue {
    JavaValue::String(v.into())
}

fn unwrapped_string(m: Option<Model>) -> String {
    match beans::unwrap(m.as_ref()).unwrap() {
        JavaValue::String(s) => s,
        _ => panic!("not a String"),
    }
}

/// `assertRoundtrip(ow, obj, expectedTMClass, expectedPOJOClass, null)`: `RoundtripTesterBean.getClass(Object)`
/// called with the wrapped object reports the class it was unwrapped to.
fn assert_roundtrip(obj_tm: &Model, expected_tm_class: &str, expected_pojo_class: &JClass) {
    assert_eq!(expected_tm_class, obj_tm.class_name());

    let seen = Rc::new(RefCell::new(None));
    let seen2 = seen.clone();
    let test_bean_tm = Bean::new("freemarker.template.DefaultObjectWrapperTest$RoundtripTesterBean", "")
        .method("getClass", &[JClass::Object], false, JClass::Object, move |a| {
            *seen2.borrow_mut() = Some(a[0].class());
            Ok(JavaValue::Null)
        })
        .model();
    let get_class_m = test_bean_tm.as_hash().unwrap().get("getClass").unwrap().unwrap();
    get_class_m.as_method().unwrap().exec(vec![Some(obj_tm.clone())]).ok().unwrap();
    let r_class = seen.borrow().clone().unwrap();
    assert!(
        expected_pojo_class.is_assignable_from(&r_class),
        "{} instanceof {}",
        r_class.name(),
        expected_pojo_class.name()
    );
}

#[test]
fn test_iterator_wrapping() {
    // testIteratorWrapping(OW0, SimpleCollection.class, Class.forName("freemarker.ext.beans.SetAdapter"));
    let it = JavaValue::Iterator(vec![s("a"), s("b"), s("c")]);
    let coll = beans::wrap(it).unwrap().unwrap();

    assert_roundtrip(&coll, "freemarker.template.SimpleCollection", &JClass::SetAdapter);

    let coll = coll.as_collection().expect("TemplateCollectionModel");
    let it_it = coll.items().ok().unwrap();
    let items: Vec<String> = it_it.into_iter().map(unwrapped_string).collect();
    assert_eq!(vec!["a", "b", "c"], items);

    let e = coll.items().err().expect("itIt2.hasNext() fails");
    assert!(e.message.contains("can be listed only once"), "{}", e.message);

    let e = coll.items().err().expect("itIt3.hasNext() fails");
    assert!(e.message.contains("can be listed only once"), "{}", e.message);
}

#[test]
fn test_char_key_fallback() {
    let one = || JavaValue::Number(Number::Int(1));
    let hash_map_s = || JavaValue::Map { entries: vec![(s("a"), one())], sorted: false };
    let sorted_map_s = || JavaValue::Map { entries: vec![(s("a"), one())], sorted: true };
    let hash_map_c = || JavaValue::Map { entries: vec![(JavaValue::Char('a' as u16), one())], sorted: false };
    let sorted_map_c = || JavaValue::Map { entries: vec![(JavaValue::Char('a' as u16), one())], sorted: true };

    let get = |map: JavaValue, key: &str| {
        let hash = beans::wrap(map).unwrap().unwrap();
        hash.as_hash().unwrap().get(key)
    };
    let unwrapped_int = |m: Option<Model>| match beans::unwrap(m.as_ref()).unwrap() {
        JavaValue::Number(n) => n,
        _ => panic!("not a Number"),
    };
    let assert_string_key_error = |r: Result<Option<Model>, freemarker::model::ModelError>| match r {
        Err(e) => assert!(e.message.to_lowercase().contains("string key"), "{}", e.message),
        Ok(_) => panic!("TreeMap<Character, _>.get(String) throws ClassCastException in FreeMarker 2.3.32"),
    };

    // for ow in [OW0] (OW22 not ported)
    assert_eq!(Number::Int(1), unwrapped_int(get(hash_map_s(), "a").ok().unwrap()));
    assert_eq!(Number::Int(1), unwrapped_int(get(hash_map_c(), "a").ok().unwrap()));
    assert_eq!(Number::Int(1), unwrapped_int(get(sorted_map_s(), "a").ok().unwrap()));
    assert_string_key_error(get(sorted_map_c(), "a"));

    assert!(get(hash_map_s(), "b").ok().unwrap().is_none());
    assert!(get(hash_map_c(), "b").ok().unwrap().is_none());
    assert!(get(sorted_map_s(), "b").ok().unwrap().is_none());
    assert_string_key_error(get(sorted_map_c(), "b"));
}

#[test]
fn test_legacy_non_list_collection_wrapping() {
    let set = JavaValue::Set(vec![s("a"), s("b"), s("c")]);
    let seq = beans::wrap(set).unwrap().unwrap();
    assert_eq!("freemarker.template.SimpleSequence", seq.class_name());
    let seq = seq.as_sequence().expect("TemplateSequenceModel");
    assert_eq!(3, seq.size().ok().unwrap());
    assert_eq!("a", unwrapped_string(seq.get(0).ok().unwrap()));
    assert_eq!("b", unwrapped_string(seq.get(1).ok().unwrap()));
    assert_eq!("c", unwrapped_string(seq.get(2).ok().unwrap()));
}
