//! `freemarker.ext.beans.IsMoreSpecificParameterTypeTest` (`test/ext/beans/IsMoreSpecificParameterTypeTest.java`):
//! `_MethodUtil.isMoreOrSameSpecificParameterType`, the overload specificity of parameter types, as a unit test of its
//! Rust port. `X.class` is `JClass::X`, a primitive `x.class` is `JClass::PrimX`; `HashMap` is the JDK class as a
//! [`JClass::Host`] with its supertypes ([`hash_map`]).
//!
//! Ported 1 of 2 upstream methods; 1 passes. Not ported: `testFixed` (inventory §4: ici, the 2.3.21 "bugfixed"
//! overload mode; Keycloak's incompatible_improvements 2.3.0 calls it with `bugfixed == false`,
//! `main:ext/beans/OverloadedMethodsSubset.java:253`). `testBuggy`'s second half passes `bugfixed == true`, as
//! upstream does; it is kept verbatim, the function takes the flag.

use freemarker::beans::{JClass, is_more_or_same_specific_parameter_type as f};

fn hash_map() -> JClass {
    JClass::host_with(
        "java.util.HashMap",
        Some(JClass::Host("java.util.AbstractMap".into())),
        vec![JClass::Map, JClass::Cloneable, JClass::Serializable],
    )
}

#[test]
fn test_buggy() {
    use JClass::*;

    assert_eq!(1, f(&String, &String, false, 0));
    assert_eq!(1, f(&PrimInt, &PrimInt, false, 0));

    assert_eq!(0, f(&PrimInt, &Integer, false, 0));
    assert_eq!(0, f(&PrimBoolean, &Boolean, false, 0));

    assert_eq!(3, f(&PrimInt, &PrimLong, false, 0));
    assert_eq!(3, f(&PrimInt, &PrimDouble, false, 0));
    assert_eq!(0, f(&PrimInt, &Long, false, 0));
    assert_eq!(0, f(&PrimInt, &Double, false, 0));
    assert_eq!(0, f(&Integer, &Long, false, 0));
    assert_eq!(0, f(&Integer, &Double, false, 0));

    assert_eq!(4, f(&hash_map(), &Map, false, 0));
    assert_eq!(4, f(&String, &CharSequence, false, 0));
    assert_eq!(4, f(&Integer, &Number, false, 0));
    assert_eq!(0, f(&PrimInt, &Number, false, 0));

    assert_eq!(0, f(&Map, &String, true, 0));
    assert_eq!(0, f(&Integer, &PrimInt, true, 0));
    assert_eq!(0, f(&Boolean, &PrimBoolean, true, 0));
    assert_eq!(0, f(&PrimInt, &PrimBoolean, true, 0));
    assert_eq!(0, f(&PrimInt, &Boolean, true, 0));
    assert_eq!(0, f(&PrimInt, &String, true, 0));
    assert_eq!(0, f(&PrimInt, &BigDecimal, true, 0));
    assert_eq!(0, f(&Long, &Integer, true, 0));
    assert_eq!(0, f(&PrimLong, &Integer, true, 0));
    assert_eq!(0, f(&Long, &PrimInt, true, 0));
    assert_eq!(0, f(&Integer, &BigDecimal, true, 0));
}
