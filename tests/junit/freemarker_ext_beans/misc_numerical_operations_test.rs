//! `freemarker.ext.beans.MiscNumericalOperationsTest` (`test/ext/beans/MiscNumericalOperationsTest.java`):
//! `BeansWrapper.forceUnwrappedNumberToType`, the coercion of a template number to a Java method's numeric parameter
//! type, as a unit test of its Rust port. `assertTrue(f(...) == n)` (identity) is equality here: Rust numbers are
//! values.
//!
//! Ported 1 of 2 upstream methods; 1 passes. Not ported: `testForceNumberArgumentsToParameterTypes` (inventory §4:
//! ici, `OverloadedFixArgsMethods` at 2.3.21 bugfixed). Assertions of the ported method left out, as they need Java
//! `Number` subclasses a host cannot hand freemarker-rs ([`Number`] is the JDK's boxed classes, `BigInteger` and
//! `BigDecimal`): the `OverloadedNumberUtil.IntegerBigDecimal` row (a 2.3.21+ overload helper class) and the seven
//! `RationalNumber` rows (a test-only `Number` subclass).

use freemarker::beans::{JClass, force_unwrapped_number_to_type as force};
use freemarker::number::{BigDecimal, Number};
use num_bigint::BigInt;

fn big_decimal(s: &str) -> Number {
    Number::BigDecimal(BigDecimal::parse(s).unwrap())
}

fn big_integer(s: &str) -> Number {
    Number::BigInteger(s.parse::<BigInt>().unwrap())
}

fn f(n: &Number, t: JClass, bugfixed: bool) -> Option<Number> {
    force(n, &t, bugfixed).unwrap()
}

#[test]
fn test_force_unwrapped_number_to_type() {
    // Usual type to to all other types:
    let n = Number::Double(123.75);
    assert_eq!(f(&n, JClass::Short, false), Some(Number::Short(123)));
    assert_eq!(f(&n, JClass::PrimShort, false), Some(Number::Short(123)));
    assert_eq!(f(&n, JClass::Byte, false), Some(Number::Byte(123)));
    assert_eq!(f(&n, JClass::PrimByte, false), Some(Number::Byte(123)));
    assert_eq!(f(&n, JClass::Integer, false), Some(Number::Int(123)));
    assert_eq!(f(&n, JClass::PrimInt, false), Some(Number::Int(123)));
    assert_eq!(f(&n, JClass::Long, false), Some(Number::Long(123)));
    assert_eq!(f(&n, JClass::PrimLong, false), Some(Number::Long(123)));
    assert_eq!(f(&n, JClass::Float, false), Some(Number::Float(123.75)));
    assert_eq!(f(&n, JClass::PrimFloat, false), Some(Number::Float(123.75)));
    assert_eq!(f(&n, JClass::Double, false), Some(n.clone()));
    assert_eq!(f(&n, JClass::PrimDouble, false), Some(n.clone()));
    let e = force(&n, &JClass::BigInteger, false).unwrap_err();
    assert_eq!(e.class, "java.lang.NumberFormatException");
    assert_eq!(f(&n, JClass::BigInteger, true), Some(big_integer("123")));
    assert_eq!(f(&n, JClass::BigDecimal, false), Some(big_decimal("123.75")));

    // Cases of conversion to BigDecimal:
    let bd = big_decimal("123");
    assert_eq!(f(&big_integer("123"), JClass::BigDecimal, false), Some(bd.clone()));
    assert_eq!(f(&bd, JClass::BigDecimal, false), Some(bd.clone()));
    assert_eq!(f(&Number::Long(123), JClass::BigDecimal, false), Some(bd.clone()));
    assert_eq!(f(&Number::Double(123.0), JClass::BigDecimal, false), Some(bd.clone()));

    // Cases of conversion to BigInteger:
    let bi = big_integer("123");
    assert_eq!(f(&big_decimal("123.6"), JClass::BigInteger, true), Some(bi.clone()));
    assert_eq!(f(&bi, JClass::BigInteger, true), Some(bi.clone()));
    assert_eq!(f(&Number::Long(123), JClass::BigInteger, true), Some(bi.clone()));
    assert_eq!(f(&Number::Double(123.6), JClass::BigInteger, true), Some(bi.clone()));

    assert_eq!(f(&n, JClass::Number, true), Some(n.clone()));
}
