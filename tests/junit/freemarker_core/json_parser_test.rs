//! `freemarker.core.JSONParserTest` (`test/core/JSONParserTest.java`): `JSONParser.parse`, the parser behind
//! `?eval_json`, as a unit test of its Rust port ([`freemarker::engine::dynamic::parse_json`]); not a `TemplateTest`.
//!
//! The class's `assertEquals(Object, TemplateModel)` compares the expected Java value with `DeepUnwrap.unwrap` of the
//! result; [`unwrap`] is that unwrapping into [`J`], which keeps the Java class of numbers (`Integer`, `Long`,
//! `BigDecimal` with its scale), so `assertNotEquals(123L, ...)` and `BigDecimal.equals` mean what they mean upstream.
//! A `JSONParseException` is the `Err` message.
//!
//! Ported 9 of 9 upstream methods; 9 pass.

use freemarker::engine::dynamic::parse_json;
use freemarker::model::Model;
use freemarker::number::{BigDecimal, Number};

/// A `DeepUnwrap`ped value.
#[derive(Debug, PartialEq)]
enum J {
    Null,
    Bool(bool),
    Str(String),
    Int(i32),
    Long(i64),
    /// `BigDecimal` as unscaled value and scale (`BigDecimal.equals`).
    Dec(String, i32),
    List(Vec<J>),
    /// `LinkedHashMap`/`ImmutableMap` (in insertion order).
    Map(Vec<(String, J)>),
}

fn dec(s: &str) -> J {
    let b = BigDecimal::parse(s).unwrap();
    J::Dec(b.unscaled.to_string(), b.scale)
}

fn unwrap(m: Option<Model>) -> J {
    let Some(m) = m else { return J::Null };
    if let Some(s) = m.as_scalar() {
        return J::Str(s.get_as_string().unwrap().unwrap());
    }
    if let Some(n) = m.as_number() {
        return match n.get_as_number().unwrap() {
            Number::Int(i) => J::Int(i),
            Number::Long(l) => J::Long(l),
            Number::BigDecimal(b) => J::Dec(b.unscaled.to_string(), b.scale),
            other => panic!("unexpected number class: {other:?}"),
        };
    }
    if let Some(b) = m.as_boolean() {
        return J::Bool(b.get_as_boolean().unwrap());
    }
    if let Some(s) = m.as_sequence() {
        return J::List((0..s.size().unwrap()).map(|i| unwrap(s.get(i).unwrap())).collect());
    }
    if let Some(h) = m.as_hash() {
        // `DeepUnwrap` of a `TemplateHashModelEx`: its `keys()`, then `get(key)` for each.
        let keys = h.keys().expect("TemplateHashModelEx").unwrap();
        return J::Map(
            keys.into_iter()
                .map(|k| {
                    let k = k.as_scalar().unwrap().get_as_string().unwrap().unwrap();
                    let v = unwrap(h.get(&k).unwrap());
                    (k, v)
                })
                .collect(),
        );
    }
    panic!("unexpected model: {}", m.class_name());
}

#[track_caller]
fn assert_parses(expected: J, json: &str) {
    match parse_json(json) {
        Ok(m) => assert_eq!(expected, unwrap(m), "JSON: {json}"),
        Err(e) => panic!("JSON {json:?} failed: {e}"),
    }
}

#[track_caller]
fn assert_parse_error_contains(json: &str, part: &str) {
    match parse_json(json) {
        Ok(_) => panic!("JSON {json:?} parsed"),
        Err(e) => assert!(e.contains(part), "{e:?} doesn't contain {part:?}"),
    }
}

fn map(entries: Vec<(&str, J)>) -> J {
    J::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn ints(is: &[i32]) -> J {
    J::List(is.iter().map(|&i| J::Int(i)).collect())
}

#[test]
fn test_objects() {
    assert_parses(map(vec![("a", J::Int(1)), ("b", J::Int(2))]), "{\"a\": 1, \"b\": 2}");
    assert_parses(map(vec![]), "{}");
    assert_parse_error_contains("{1: 1}", "string key");
}

#[test]
fn test_lists() {
    assert_parses(ints(&[1, 2]), "[1, 2]");
    assert_parses(J::List(vec![]), "[]");
}

#[test]
fn test_strings() {
    assert_parses(J::Str("".into()), "\"\"");
    assert_parses(J::Str(" ".into()), "\" \"");
    assert_parses(J::Str("'".into()), "\"'\"");
    assert_parses(J::Str("foo".into()), "\"foo\"");
    assert_parses(
        J::Str("\" \\ / \u{8} \u{c} \n \r \t \u{feff}".into()),
        &("\"".to_string() + "\\\" \\\\ \\/ \\b \\f \\n \\r \\t \\uFEFF" + "\""),
    );
}

#[test]
fn test_numbers() {
    assert_parses(J::Int(0), "0");
    assert_parses(J::Int(123), "123");
    assert_parses(J::Int(-123), "-123");
    assert_ne!(J::Long(123), unwrap(parse_json("123").unwrap()));
    assert_parses(J::Int(2147483647), "2147483647");
    assert_parses(J::Long(2147483648), "2147483648");
    assert_parses(J::Int(-2147483648), "-2147483648");
    assert_parses(J::Long(-2147483649), "-2147483649");
    assert_parses(J::Int(-123), "-1.23E2");
    assert_parses(dec("1.23"), "1.23");
    assert_parses(dec("-1.23"), "-1.23");
    assert_parses(dec("12.3"), "1.23E1");
    assert_parses(dec("0.123"), "123E-3");
}

#[test]
fn test_keywords() {
    assert_parses(J::Null, "null");
    assert_parses(J::Bool(true), "true");
    assert_parses(J::Bool(false), "false");
    assert_parse_error_contains("NULL", "quoted");
}

#[test]
fn test_block_comments() {
    assert_parses(ints(&[1, 2]), "/**/[/**/1/**/, /**/2/**/]/**/");
    assert_parses(ints(&[1, 2]), "/*x*/[/*x*/1/*x*/, /*x*/2/*x*/]/*x*/");
    assert_parses(ints(&[1]), " /*x*/ /**//**/ [ /*x*/ /*\n*//***/ 1 ]");
    assert_parse_error_contains("/*", "Unclosed comment");
    assert_parse_error_contains("[/*]", "Unclosed comment");
}

#[test]
fn test_line_comments() {
    assert_parses(ints(&[1, 2]), "//c1\n[ //c2\n1, //c3\n 2//c5\n] //c4");
    assert_parses(ints(&[1, 2]), "// c1\n//\r// c2\r\n// c3\r\n[ 1, 2 ]//");
    assert_parses(ints(&[1, 2]), "[1, 2]\n//\n");
}

#[test]
fn test_whitespace() {
    assert_parses(ints(&[1, 2]), "  [  1  ,\n2  ]  ");
    assert_parses(ints(&[1, 2]), "\u{feff}[\u{a0}1\u{a0},2]");
}

#[test]
fn test_mixed() {
    let m = map(vec![("x", J::Int(1)), ("y", J::Null)]);
    assert_parses(
        J::List(vec![map(vec![("a", map(vec![]))]), map(vec![("b", J::List(vec![m, J::Bool(true), J::Null]))])]),
        &("".to_string()
            + "[\n"
            + "{\"a\":{}},\n"
            + "{\"b\":\n"
            + "["
            + "{\"x\":1, \"y\": null},"
            + "true,"
            + "null"
            + "] // comment\n"
            + "}\n"
            + "]"),
    );
}
