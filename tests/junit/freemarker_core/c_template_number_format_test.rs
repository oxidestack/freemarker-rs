//! `freemarker.core.CTemplateNumberFormatTest` (`test/core/CTemplateNumberFormatTest.java`): `JSONCFormat`'s number
//! format (`CTemplateNumberFormat`), as [`CFormat::Json`]'s [`CFormat::format_number`], on each number class and
//! its negation.
//!
//! Ported 5 of 5 upstream methods; 5 pass.

use freemarker::engine::numfmt::CFormat;
use freemarker::number::{BigDecimal, Number};
use num_bigint::BigInt;

/// `testFormat(n, expectedResult)`.
#[track_caller]
fn test_format(n: Number, expected_result: &str) {
    let actual_result = CFormat::Json.format_number(&n);
    assert_format_result(&n, &actual_result, expected_result);

    if actual_result != "NaN" && actual_result != "0" && !actual_result.starts_with('-') {
        let negative_n = negate(&n);
        let actual_result = CFormat::Json.format_number(&negative_n);
        assert_format_result(&negative_n, &actual_result, &format!("-{expected_result}"));
    }
}

fn negate(n: &Number) -> Number {
    match n {
        Number::Int(v) => Number::Int(-v),
        Number::BigDecimal(v) => Number::BigDecimal(v.negate()),
        Number::Double(v) => Number::Double(-v),
        Number::Float(v) => Number::Float(-v),
        Number::Long(v) => Number::Long(-v),
        // `-n.shortValue()` and `-n.byteValue()` are int.
        Number::Short(v) => Number::Int(-(*v as i32)),
        Number::Byte(v) => Number::Int(-(*v as i32)),
        Number::BigInteger(v) => Number::BigInteger(-v),
    }
}

#[track_caller]
fn assert_format_result(n: &Number, actual_result: &str, expected_result: &str) {
    if actual_result != expected_result {
        panic!("When formatting {}, expected \"{expected_result}\", but got \"{actual_result}\".", n.to_java_string());
    }
}

fn d(v: f64) -> Number {
    Number::Double(v)
}

fn f(v: f32) -> Number {
    Number::Float(v)
}

fn big_integer(s: &str) -> Number {
    Number::BigInteger(s.parse::<BigInt>().unwrap())
}

fn big_decimal(s: &str) -> Number {
    Number::BigDecimal(BigDecimal::parse(s).unwrap())
}

#[test]
fn test_format_double() {
    test_format(d(1.0), "1");
    test_format(d(1.2), "1.2");
    test_format(d(9007199254740991f64), "9007199254740991");
    test_format(d(9007199254740992f64), "9007199254740992");
    test_format(d(9007199254740994f64), "9.007199254740994E15");
    test_format(d(10000000000000000f64), "1E16");
    test_format(d(12300000000000000f64), "1.23E16");
    test_format(d(f64::NAN), "NaN");
    test_format(d(f64::INFINITY), "Infinity");
    test_format(d(f64::NEG_INFINITY), "-Infinity");
    test_format(d(1.9E-6), "0.0000019");
    test_format(d(9.5E-7), "9.5E-7");
    test_format(d(9999999.5), "9999999.5");
    test_format(d(10000000.5), "10000000.5");
}

#[test]
fn test_format_float() {
    test_format(f(1.0), "1");
    test_format(f(1.2), "1.2");
    test_format(f(16777215f32), "16777215");
    test_format(f(16777216f32), "16777216");
    test_format(f(16777218f32), "1.6777218E7");
    test_format(f(100000000f32), "1E8");
    test_format(f(123000000f32), "1.23E8");
    test_format(f(f32::NAN), "NaN");
    test_format(f(f32::INFINITY), "Infinity");
    test_format(f(f32::NEG_INFINITY), "-Infinity");
    test_format(f(1.9E-6), "0.0000019");
    test_format(f(9.5E-7), "9.5E-7");
    test_format(f(1000000.5), "1000000.5");
    // For float, values >= 1E7 has ulp >= 1, so we don't have to deal with non-wholes in that range.
}

#[test]
fn test_format_big_integer() {
    test_format(big_integer("-0"), "0");
    test_format(big_integer("1"), "1");
    test_format(big_integer("9000000000000000000000"), "9000000000000000000000");
}

#[test]
fn test_format_big_decimal_whole_numbers() {
    test_format(big_decimal("-0"), "0");
    test_format(big_decimal("1.0"), "1");
    test_format(big_decimal("10E-1"), "1");
    test_format(big_decimal("0.01E2"), "1");
    test_format(big_decimal("9000000000000000000000"), "9000000000000000000000");
    test_format(big_decimal("9e21"), "9000000000000000000000");
    test_format(big_decimal("9e100"), "9E+100");
}

#[test]
fn test_format_big_decimal_non_whole_numbers() {
    test_format(big_decimal("0.1"), "0.1");
    test_format(big_decimal("1E-1"), "0.1");
    test_format(big_decimal("0.0000001"), "1E-7");
    test_format(big_decimal("0.00000010"), "1E-7");
    test_format(big_decimal("0.000000999"), "9.99E-7");
    test_format(big_decimal("-0.0000001"), "-1E-7");
    test_format(big_decimal("0.000000123"), "1.23E-7");
    test_format(big_decimal("1E-6"), "0.000001");
    test_format(big_decimal("0.0000010"), "0.000001");
    test_format(big_decimal("1.0000000001"), "1.0000000001");
    test_format(big_decimal("1000000000.5"), "1000000000.5");
}
