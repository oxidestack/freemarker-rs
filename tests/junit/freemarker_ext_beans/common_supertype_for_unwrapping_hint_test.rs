//! `freemarker.ext.beans.CommonSupertypeForUnwrappingHintTest`
//! (`test/ext/beans/CommonSupertypeForUnwrappingHintTest.java`): `OverloadedMethodsSubset.getCommonSupertypeForUnwrappingHint`
//! of the `buggy` subset (`BeansWrapper(VERSION_2_3_20).is2321Bugfixed()`, the pre-2.3.21 mode Keycloak's
//! incompatible_improvements 2.3.0 uses), as a unit test of its Rust port. `X.class` is `JClass::X`, `x.class` of a
//! primitive is `JClass::PrimX`, `x[].class` is [`JClass::array_of`]; the test's own nested classes and interfaces
//! (`I1`, `C1I1`, ...) and `StringBuilder` are host classes declared with their JDK 21 supertypes.
//!
//! Ported 7 of 11 upstream methods; 7 pass: `testSame`, `testInterfaces`, `testArrayAndOther` (their `buggy` calls;
//! the `fixed` calls of these three shared helpers are left out), `testBuggyInterfaces`,
//! `testArrayAndDifferentArrayBuggy`, `testBuggyPrimitive`, `testBuggyMisc`. Not ported (inventory §4: ici, the
//! 2.3.21 bugfixed mode): `testFixedInterfaces`, `testArrayAndDifferentArrayFixed`, `testFixedPrimitive`,
//! `testFixedMisc`, and the `fixed` halves above.

use freemarker::beans::{JClass, common_supertype_for_unwrapping_hint};

const PREFIX: &str = "freemarker.ext.beans.CommonSupertypeForUnwrappingHintTest$";

fn i1() -> JClass {
    JClass::host_interface(format!("{PREFIX}I1"), vec![])
}
fn i2() -> JClass {
    JClass::host_interface(format!("{PREFIX}I2"), vec![])
}
fn class(name: &str, superclass: Option<JClass>, interfaces: Vec<JClass>) -> JClass {
    JClass::host_with(format!("{PREFIX}{name}"), superclass, interfaces)
}
fn c1_i1() -> JClass {
    class("C1I1", None, vec![i1()])
}
fn c2_ext_c1_i1() -> JClass {
    class("C2ExtC1I1", Some(c1_i1()), vec![])
}
fn c3_ext_c1_i1() -> JClass {
    class("C3ExtC1I1", Some(c1_i1()), vec![])
}
fn c3_i1_i2() -> JClass {
    class("C3I1I2", None, vec![i1(), i2()])
}
fn c4_i1_i2() -> JClass {
    class("C4I1I2", None, vec![i1(), i2()])
}
fn c5_i1() -> JClass {
    class("C5I1", None, vec![i1()])
}
fn i1_i2() -> JClass {
    JClass::host_interface(format!("{PREFIX}I1I2"), vec![i1(), i2()])
}
fn c6() -> JClass {
    class("C6", None, vec![])
}
fn c7_ext_c6_i1() -> JClass {
    class("C7ExtC6I1", Some(c6()), vec![i1()])
}
fn c8_ext_c6_i1() -> JClass {
    class("C8ExtC6I1", Some(c6()), vec![i1()])
}

/// `java.lang.StringBuilder` (JDK 21): `extends AbstractStringBuilder implements Appendable, Serializable,
/// Comparable<StringBuilder>, CharSequence`; `AbstractStringBuilder implements Appendable, CharSequence`.
fn string_builder() -> JClass {
    let appendable = JClass::host_interface("java.lang.Appendable", vec![]);
    let asb =
        JClass::host_with("java.lang.AbstractStringBuilder", None, vec![appendable.clone(), JClass::CharSequence]);
    JClass::host_with(
        "java.lang.StringBuilder",
        Some(asb),
        vec![appendable, JClass::Serializable, JClass::Comparable, JClass::CharSequence],
    )
}

fn arr(c: JClass) -> JClass {
    JClass::array_of(c)
}

/// `buggy.getCommonSupertypeForUnwrappingHint(c1, c2)`.
fn buggy(c1: JClass, c2: JClass) -> JClass {
    common_supertype_for_unwrapping_hint(&c1, &c2)
}

#[test]
fn test_same() {
    use JClass::*;
    // testSame(buggy); testSame(fixed) not ported
    assert_eq!(PrimChar, buggy(PrimChar, PrimChar));
    assert_eq!(Integer, buggy(Integer, Integer));
    assert_eq!(String, buggy(String, String));
}

#[test]
fn test_interfaces() {
    use JClass::*;
    // testInterfaces(fixed) not ported; testInterfaces(buggy):
    assert_eq!(Serializable, buggy(String, Number));
    assert_eq!(c1_i1(), buggy(c2_ext_c1_i1(), c3_ext_c1_i1()));
    assert_eq!(Object, buggy(c3_i1_i2(), c4_i1_i2()));
    assert_eq!(i1(), buggy(c3_i1_i2(), c5_i1()));
    assert_eq!(i1(), buggy(c3_i1_i2(), i1()));
    assert_eq!(i2(), buggy(c3_i1_i2(), i2()));
    assert_eq!(i1(), buggy(i1_i2(), i1()));
    assert_eq!(i2(), buggy(i1_i2(), i2()));
}

#[test]
fn test_buggy_interfaces() {
    use JClass::*;
    assert_eq!(Object, buggy(String, string_builder()));
    assert_eq!(Object, buggy(c7_ext_c6_i1(), c8_ext_c6_i1()));
}

#[test]
fn test_array_and_other() {
    use JClass::*;
    // testArrayAndOther(buggy); testArrayAndOther(fixed) not ported
    assert_eq!(Serializable, buggy(arr(PrimInt), String));
    assert_eq!(Serializable, buggy(arr(Object), String));

    assert_eq!(Object, buggy(arr(PrimInt), List));
    assert_eq!(Object, buggy(arr(Object), List));

    assert_eq!(arr(PrimInt), buggy(arr(PrimInt), arr(PrimInt)));
    assert_eq!(arr(Object), buggy(arr(Object), arr(Object)));
}

#[test]
fn test_array_and_different_array_buggy() {
    use JClass::*;
    assert_eq!(Object, buggy(arr(PrimInt), arr(Object)));
    assert_eq!(Object, buggy(arr(PrimInt), arr(PrimLong)));
}

#[test]
fn test_buggy_primitive() {
    use JClass::*;
    assert_eq!(Object, buggy(PrimInt, Integer));
    assert_eq!(Integer, buggy(Integer, PrimInt));
    assert_eq!(Object, buggy(PrimInt, Long));
    assert_eq!(Object, buggy(Long, PrimInt));
    assert_eq!(Object, buggy(Integer, PrimLong));
    assert_eq!(Object, buggy(PrimLong, Integer));
    assert_eq!(Object, buggy(PrimBoolean, Boolean));
    assert_eq!(Object, buggy(Boolean, PrimBoolean));
    assert_eq!(Object, buggy(PrimChar, Character));
    assert_eq!(Character, buggy(Character, PrimChar));
    assert_eq!(Object, buggy(PrimInt, PrimShort));
    assert_eq!(Object, buggy(PrimShort, PrimInt));
}

#[test]
fn test_buggy_misc() {
    use JClass::*;
    assert_eq!(Object, buggy(Long, Integer));
}
