//! `freemarker.core.ArithmeticEngineTest` (`test/core/ArithmeticEngineTest.java`): `BIGDECIMAL_ENGINE.compareNumbers`
//! ([`Number::compare`]) and `toNumber` ([`freemarker::number::engine::to_number`]).
//!
//! Ported 6 of 6 upstream methods; 6 pass. `toNumberTest`'s `CONSERVATIVE_ENGINE` assertions are left out:
//! freemarker-rs has only the BigDecimal engine, as the `arithmetic_engine` setting is never set (Keycloak keeps the
//! default `BIGDECIMAL_ENGINE`; inventory §4, java-config).

use freemarker::number::engine::to_number;
use freemarker::number::{BigDecimal, Number};
use num_bigint::BigInt;

/// `BIGDECIMAL_ENGINE.compareNumbers(a, b)`.
fn compare_numbers(a: impl Into<N>, b: impl Into<N>) -> i32 {
    let (a, b) = (a.into().0, b.into().0);
    a.compare(&b).unwrap_or_else(|e| panic!("{a:?} vs {b:?}: {e}")) as i32
}

/// A Java `Number` argument, boxed as Java would box the literal.
struct N(Number);

impl From<i32> for N {
    fn from(v: i32) -> N {
        N(Number::Int(v))
    }
}
impl From<i64> for N {
    fn from(v: i64) -> N {
        N(Number::Long(v))
    }
}
impl From<i16> for N {
    fn from(v: i16) -> N {
        N(Number::Short(v))
    }
}
impl From<i8> for N {
    fn from(v: i8) -> N {
        N(Number::Byte(v))
    }
}
impl From<f64> for N {
    fn from(v: f64) -> N {
        N(Number::Double(v))
    }
}
impl From<f32> for N {
    fn from(v: f32) -> N {
        N(Number::Float(v))
    }
}
impl From<Number> for N {
    fn from(v: Number) -> N {
        N(v)
    }
}

/// `new BigDecimal(s)`.
fn big_decimal(s: &str) -> Number {
    Number::BigDecimal(BigDecimal::parse(s).unwrap())
}

fn big_integer(s: &str) -> Number {
    Number::BigInteger(s.parse::<BigInt>().unwrap())
}

/// `Double.MIN_VALUE`.
const DOUBLE_MIN_VALUE: f64 = 4.9E-324;

#[test]
fn compare_numbers_zero_test() {
    assert_eq!(0, compare_numbers(0, big_decimal("-0")));
    assert_eq!(0, compare_numbers(0.0, big_decimal("-0")));
    assert_eq!(0, compare_numbers(-0.0, big_decimal("+0")));
    assert_eq!(0, compare_numbers(-0.0, 0.0));
}

#[test]
fn compare_numbers_no_rounding_glitch_test() {
    assert_eq!(0, compare_numbers(1.1, big_decimal("1.1")));
    assert_eq!(-1, compare_numbers(DOUBLE_MIN_VALUE, DOUBLE_MIN_VALUE.next_up()));
    // "" + Math.nextUp(Double.MIN_VALUE) is Double.toString: "1.0E-323".
    assert_eq!(
        -1,
        compare_numbers(DOUBLE_MIN_VALUE, big_decimal(&Number::Double(DOUBLE_MIN_VALUE.next_up()).to_java_string()))
    );
}

#[test]
fn compare_numbers_same_type_test() {
    assert_eq!(-1, compare_numbers(1, 2));
    assert_eq!(-1, compare_numbers(1i64, 2i64));
    assert_eq!(-1, compare_numbers(1i16, 2i16));
    assert_eq!(-1, compare_numbers(1i8, 2i8));
    assert_eq!(-1, compare_numbers(1.0, 2.0));
    assert_eq!(-1, compare_numbers(1.0f32, 2.0f32));
    assert_eq!(-1, compare_numbers(big_decimal("1"), big_decimal("10")));
}

#[test]
fn compare_numbers_scale_does_not_matter_test() {
    assert_eq!(0, compare_numbers(1.0, big_decimal("1")));
    assert_eq!(0, compare_numbers(1.0, big_decimal("1.00")));
    assert_eq!(0, compare_numbers(1.0f32, big_decimal("0.1E1")));
    assert_eq!(0, compare_numbers(1, big_decimal("1.0")));
}

#[test]
fn compare_numbers_infinity_test() {
    for is_float in [false, true] {
        let inf = |float: bool, neg: bool| {
            let d = if neg { f64::NEG_INFINITY } else { f64::INFINITY };
            if float { Number::Float(d as f32) } else { Number::Double(d) }
        };
        let neg_inf = inf(is_float, true);
        let pos_inf = inf(is_float, false);
        assert_eq!(-1, compare_numbers(neg_inf.clone(), pos_inf.clone()));
        assert_eq!(1, compare_numbers(pos_inf.clone(), neg_inf.clone()));
        assert_eq!(0, compare_numbers(pos_inf.clone(), pos_inf.clone()));
        assert_eq!(0, compare_numbers(neg_inf.clone(), neg_inf.clone()));

        let other_neg_inf = inf(!is_float, true);
        let other_pos_inf = inf(!is_float, false);
        assert_eq!(-1, compare_numbers(neg_inf.clone(), other_pos_inf.clone()));
        assert_eq!(1, compare_numbers(pos_inf.clone(), other_neg_inf.clone()));
        assert_eq!(0, compare_numbers(pos_inf.clone(), other_pos_inf.clone()));
        assert_eq!(0, compare_numbers(neg_inf.clone(), other_neg_inf.clone()));

        for one in [
            big_decimal("1"),
            Number::Double(1.0),
            Number::Float(1.0),
            Number::Int(1),
            Number::Long(1),
            Number::Byte(1),
            Number::Short(1),
            big_integer("1"),
            big_decimal("-1"),
            Number::Double(-1.0),
            Number::Float(-1.0),
            Number::Int(-1),
            Number::Long(-1),
            Number::Byte(-1),
            Number::Short(-1),
            big_integer("-1"),
            big_decimal("0"),
            Number::Double(0.0),
            Number::Float(0.0),
            Number::Int(0),
            Number::Long(0),
            Number::Byte(0),
            Number::Short(0),
            big_integer("0"),
        ] {
            assert_eq!(-1, compare_numbers(neg_inf.clone(), one.clone()));
            assert_eq!(1, compare_numbers(pos_inf.clone(), one.clone()));
            assert_eq!(1, compare_numbers(one.clone(), neg_inf.clone()));
            assert_eq!(-1, compare_numbers(one.clone(), pos_inf.clone()));
        }
    }
}

#[test]
fn to_number_test() {
    // BIGDECIMAL_ENGINE only (the loop's CONSERVATIVE_ENGINE iteration is out).
    let to_number = |s: &str| to_number(s).unwrap_or_else(|| panic!("NumberFormatException for {s:?}"));
    assert_eq!(Number::Double(f64::INFINITY), to_number("INF"));
    assert_eq!(Number::Double(f64::NEG_INFINITY), to_number("-INF"));
    assert_eq!(Number::Double(f64::NEG_INFINITY), to_number("-Infinity"));
    assert_eq!(Number::Double(f64::INFINITY), to_number("Infinity"));
    match to_number("NaN") {
        Number::Double(d) => assert!(d.is_nan()),
        n => panic!("not a Double: {n:?}"),
    }

    // BigDecimal.equals: same value and scale.
    assert_eq!(big_decimal("1234567"), to_number("1234567"));
    assert_eq!(big_decimal("12345678901234"), to_number("12345678901234"));
    assert_eq!(big_decimal("12345678901234567890"), to_number("12345678901234567890"));
    assert_eq!(big_decimal("1.9"), to_number("1.9"));
    assert_eq!(big_decimal("0.9"), to_number(".9"));
}
