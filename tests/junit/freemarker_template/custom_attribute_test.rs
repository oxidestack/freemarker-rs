//! `freemarker.template.CustomAttributeTest` (`test/template/CustomAttributeTest.java`): `#ftl attributes={...}`
//! header values read back as custom attributes, and the `Template`/`CustomAttribute` custom attribute API.
//!
//! Ported 3 of 7 upstream methods; 3 pass.
//! `getCustomAttribute(name)` is [`freemarker::parser::Template::custom_attribute`] (the value `DeepUnwrap`s to),
//! `getCustomAttributeNames()` the names of [`freemarker::parser::Template::custom_attributes`].
//! The 3 ported methods keep their header-parse assertions; their tails that `setCustomAttribute` or
//! `removeCustomAttribute` a Java object are out (java-api: the mutable custom attribute store of a `Template`).
//! Not ported (java-api, the inventory's reason: `CustomAttribute` and `Template` Java API with no template input):
//! - `testStringKey`, `testRemoveFromEmptySet`: `setCustomAttribute`/`removeCustomAttribute` with Java objects.
//! - `testObjectKey`, `testScopes`: `CustomAttribute` objects as keys, in template, environment and configuration
//!   scope.

use freemarker::beans::JavaValue;
use freemarker::number::Number;
use freemarker::parser::{ParserConfig, Template};

use crate::template_test::V_2_3_22;

const KEY_1: &str = "key1";
const KEY_2: &str = "key2";
const KEY_3: &str = "key3";

/// `VALUE_BIGDECIMAL = BigDecimal.valueOf(22)`.
const VALUE_BIGDECIMAL: &str = "22";

#[test]
fn test_ftl_header() {
    let t = template(
        &("<#ftl attributes={".to_string()
            + "'"
            + KEY_1
            + "': [ 's', 2, true, {  'a': 'A' } ], "
            + "'"
            + KEY_2
            + "': "
            + VALUE_BIGDECIMAL
            + " "
            + "}>"),
    );

    assert_eq!(vec![KEY_1, KEY_2], sort(custom_attribute_names(&t)));
    // VALUE_LIST = ImmutableList.of("s", BigDecimal.valueOf(2), Boolean.TRUE, ImmutableMap.of("a", "A"))
    match t.custom_attribute(KEY_1) {
        Ok(Some(JavaValue::List(items))) => {
            assert_eq!(items.len(), 4);
            assert_string(&items[0], "s");
            assert_big_decimal(&items[1], "2");
            assert!(matches!(items[2], JavaValue::Boolean(true)));
            match &items[3] {
                JavaValue::Map { entries, .. } => {
                    assert_eq!(entries.len(), 1);
                    assert_string(&entries[0].0, "a");
                    assert_string(&entries[0].1, "A");
                }
                _ => panic!("not a Map: {}", describe(&items[3])),
            }
        }
        other => panic!("not a List: {:?}", other.map(|v| v.as_ref().map(describe))),
    }
    assert_big_decimal(&t.custom_attribute(KEY_2).unwrap().unwrap(), VALUE_BIGDECIMAL);
}

#[test]
fn test_ftl2_header() {
    let t = abc_template();

    assert_eq!(vec![KEY_1, KEY_2, KEY_3], sort(custom_attribute_names(&t)));
    assert_string(&t.custom_attribute(KEY_1).unwrap().unwrap(), "a");
    assert_string(&t.custom_attribute(KEY_2).unwrap().unwrap(), "b");
    assert_string(&t.custom_attribute(KEY_3).unwrap().unwrap(), "c");
}

#[test]
fn test_ftl3_header() {
    let t = abc_template();

    assert_eq!(vec![KEY_1, KEY_2, KEY_3], sort(custom_attribute_names(&t)));
    assert_string(&t.custom_attribute(KEY_1).unwrap().unwrap(), "a");
    assert_string(&t.custom_attribute(KEY_2).unwrap().unwrap(), "b");
    assert_string(&t.custom_attribute(KEY_3).unwrap().unwrap(), "c");
}

/// The template `testFtl2Header` and `testFtl3Header` share.
fn abc_template() -> Template {
    template(
        &("<#ftl attributes={".to_string()
            + "'"
            + KEY_1
            + "': 'a', "
            + "'"
            + KEY_2
            + "': 'b', "
            + "'"
            + KEY_3
            + "': 'c' "
            + "}>"),
    )
}

/// `new Template(null, ftl, new Configuration(Configuration.VERSION_2_3_22))`.
fn template(ftl: &str) -> Template {
    let cfg = ParserConfig { incompatible_improvements: V_2_3_22, ..ParserConfig::default() };
    freemarker::parse(ftl, None, &cfg).expect("parses")
}

/// `getCustomAttributeNames()`.
fn custom_attribute_names(t: &Template) -> Vec<&str> {
    t.custom_attributes.iter().map(|(n, _)| n.as_str()).collect()
}

fn sort(mut names: Vec<&str>) -> Vec<&str> {
    names.sort();
    names
}

#[track_caller]
fn assert_string(v: &JavaValue, expected: &str) {
    assert!(matches!(v, JavaValue::String(s) if s == expected), "expected {expected:?}, got {}", describe(v));
}

/// `assertEquals(BigDecimal, value)`: a `BigDecimal` equal to `new BigDecimal(expected)`, scale included.
#[track_caller]
fn assert_big_decimal(v: &JavaValue, expected: &str) {
    let expected = freemarker::number::BigDecimal::parse(expected).unwrap();
    assert!(matches!(v, JavaValue::Number(Number::BigDecimal(d)) if *d == expected), "got {}", describe(v));
}

fn describe(v: &JavaValue) -> String {
    format!("{} {}", v.class().name(), freemarker::beans::java_to_string(v).unwrap_or_default())
}
