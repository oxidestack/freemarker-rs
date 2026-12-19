//! `freemarker.core.CAndCnBuiltInTest` (`test/core/CAndCnBuiltInTest.java`): `?c` and `?cn` on numbers, strings,
//! booleans, dates and null, across incompatible_improvements (the default `c_format` is `legacy` below 2.3.32,
//! "JavaScript or JSON" from 2.3.32) and with each standard `c_format` set on the configuration.
//!
//! Ported 5 of 5 upstream methods; 5 pass. One expected string differs from upstream: NaN below
//! incompatible_improvements 2.3.21 is JDK 21's `NaN`, not Java 8's `\u{FFFD}` (see [`US_NAN_SYMBOL`]).

use freemarker::beans::{JavaValue, wrap};
use freemarker::engine::numfmt::CFormat;
use freemarker::model::{DateClass, Model};
use freemarker::number::{BigDecimal, Number};

use crate::template_test::{TemplateTest, V_2_3_0, V_2_3_20, V_2_3_21, V_2_3_31, V_2_3_32};

/// `DecimalFormatSymbols(Locale.US).getNaN()`, what `LegacyCFormat`'s 2.3.0 prototype prints for NaN. Upstream
/// expects `"\u{FFFD}"`, the Java 8 (COMPAT) locale data its suite was written on; Keycloak's JDK 21 (CLDR) has
/// `"NaN"`, as the oracle shows (freemarker-rs render vector `locales/upstream-number-format`, and
/// `docs/upstream-tests.md`'s `number-format` row). The only change to the upstream expectations.
const US_NAN_SYMBOL: &str = "NaN";

fn java(v: JavaValue) -> Model {
    wrap(v).unwrap().unwrap()
}

fn num(n: Number) -> Model {
    java(JavaValue::Number(n))
}

/// `@Before addModelVariables()`.
fn t() -> TemplateTest {
    let mut t = TemplateTest::default();
    let bd = |s: &str| num(Number::BigDecimal(BigDecimal::parse(s).unwrap()));
    t.add_to_data_model("double1", num(Number::Double(1.0)));
    t.add_to_data_model("double2", num(Number::Double(1.000000000000001)));
    t.add_to_data_model("double3", num(Number::Double(0.0000000000000001)));
    t.add_to_data_model("double4", num(Number::Double(-0.0000000000000001)));
    t.add_to_data_model("bigDecimal1", bd("1"));
    t.add_to_data_model("bigDecimal2", bd("0.0000000000000001"));
    t.add_to_data_model("doubleInf", num(Number::Double(f64::INFINITY)));
    t.add_to_data_model("doubleNegativeInf", num(Number::Double(f64::NEG_INFINITY)));
    t.add_to_data_model("doubleNaN", num(Number::Double(f64::NAN)));
    t.add_to_data_model("floatInf", num(Number::Float(f32::INFINITY)));
    t.add_to_data_model("floatNegativeInf", num(Number::Float(f32::NEG_INFINITY)));
    t.add_to_data_model("floatNaN", num(Number::Float(f32::NAN)));
    t.add_to_data_model("string", java(JavaValue::String("a\nb\u{0000}c".into())));
    t.add_to_data_model("long", num(Number::Long(i64::MAX)));
    t.add_to_data_model("int", num(Number::Int(i32::MAX)));
    t.add_to_data_model("bigInteger", num(Number::BigInteger("123456789123456789123456789123456789".parse().unwrap())));
    t.add_to_data_model("dateTime", java(JavaValue::Date(1671641049876, DateClass::SqlTimestamp)));
    t.add_to_data_model("booleanTrue", java(JavaValue::Boolean(true)));
    t.add_to_data_model("booleanFalse", java(JavaValue::Boolean(false)));
    t
}

#[test]
fn test_c_with_number() {
    test_with_number("c");
}

#[test]
fn test_cn_with_number() {
    test_with_number("cn");
}

fn test_with_number(built_in_name: &str) {
    let mut t = t();
    for ici in [V_2_3_20, V_2_3_21, V_2_3_31, V_2_3_32] {
        test_with_number_at(&mut t, built_in_name, ici);
    }
}

fn test_with_number_at(t: &mut TemplateTest, built_in_name: &str, ici: u32) {
    // Always the same
    t.assert_output(&format!("${{double1? {built_in_name}}}"), "1");
    t.assert_output(&format!("${{double2?{built_in_name}}}"), "1.000000000000001");
    t.assert_output(&format!("${{bigDecimal1? {built_in_name}}}"), "1");
    t.assert_output(&format!("${{int? {built_in_name}}}"), &i32::MAX.to_string());
    t.assert_output(&format!("${{long? {built_in_name}}}"), &i64::MAX.to_string());
    t.assert_output(&format!("${{bigInteger? {built_in_name}}}"), "123456789123456789123456789123456789");

    t.incompatible_improvements = ici;
    if ici >= V_2_3_32 {
        t.assert_output(&format!("${{double3?{built_in_name}}}"), "1E-16");
        t.assert_output(&format!("${{double4?{built_in_name}}}"), "-1E-16");
        t.assert_output(&format!("${{bigDecimal2?{built_in_name}}}"), "1E-16");
    } else {
        t.assert_output(&format!("${{double3?{built_in_name}}}"), "0.0000000000000001");
        t.assert_output(&format!("${{double4?{built_in_name}}}"), "-0.0000000000000001");
        t.assert_output(&format!("${{bigDecimal2?{built_in_name}}}"), "0.0000000000000001");
    }

    for type_ in ["float", "double"] {
        let (expected_inf, expected_nan) = if ici >= V_2_3_32 {
            ("Infinity", "NaN")
        } else if ici >= V_2_3_21 {
            ("INF", "NaN")
        } else {
            ("\u{221E}", US_NAN_SYMBOL)
        };
        t.assert_output(&format!("${{{type_}Inf?{built_in_name}}}"), expected_inf);
        t.assert_output(&format!("${{{type_}NegativeInf?{built_in_name}}}"), &format!("-{expected_inf}"));
        t.assert_output(&format!("${{{type_}NaN?{built_in_name}}}"), expected_nan);
    }
}

#[test]
fn test_with_non_number() {
    let mut t = t();
    for ici in [V_2_3_0, V_2_3_31, V_2_3_32] {
        test_with_non_number_at(&mut t, "c", ici);
        test_with_non_number_at(&mut t, "cn", ici);
    }
}

fn test_with_non_number_at(t: &mut TemplateTest, built_in_name: &str, ici: u32) {
    t.incompatible_improvements = ici;
    t.assert_output(&format!("${{string?{built_in_name}}}"), "\"a\\nb\\u0000c\"");
    t.assert_output(&format!("${{booleanTrue?{built_in_name}}}"), "true");
    t.assert_output(&format!("${{booleanFalse?{built_in_name}}}"), "false");
    t.assert_error_contains(&format!("${{dateTime?{built_in_name}}}"), &["Expected a number, boolean, or string"]);
}

#[test]
fn test_c_formats_with_string() {
    let mut t = t();
    t.c_format = Some(CFormat::JavaScript);
    t.assert_output("${string?c}", "\"a\\nb\\x00c\"");
    t.c_format = Some(CFormat::Json);
    t.assert_output("${string?c}", "\"a\\nb\\u0000c\"");
    t.c_format = Some(CFormat::JavaScriptOrJson);
    t.assert_output("${string?c}", "\"a\\nb\\u0000c\"");
    t.c_format = Some(CFormat::Xs);
    t.assert_output("${string?c}", "a\nb\u{0000}c");
}

#[test]
fn test_with_null() {
    let t = t();
    t.assert_output("${noSuchVar?cn}", "null");
    t.assert_error_contains("${noSuchVar?c}", &["null or missing"]);
}
