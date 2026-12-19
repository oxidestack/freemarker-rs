//! `freemarker.ext.beans.DefaultObjectWrapperMemberAccessPolicyTest`
//! (`test/ext/beans/DefaultObjectWrapperMemberAccessPolicyTest.java`): what a `DefaultObjectWrapper` with the default
//! `MemberAccessPolicy` exposes of a POJO. The default policy does not depend on incompatible_improvements
//! (`main:ext/beans/DefaultMemberAccessPolicy.java:58-62`), so upstream's `VERSION_2_3_30` wrapper answers as
//! Keycloak's 2.3.0 one does.
//!
//! The test classes are described to [`freemarker::beans`] as [`Bean`]s with their public members, which is what the
//! default policy leaves of them: non-public members are never described, `Object`'s methods are not part of a
//! [`Bean`] (so `notify` and the "unsafe" `wait()`/`wait(long)`/`wait(long, int)` overloads, which the default policy
//! blacklists, are absent, and `wait` is `C`'s own `wait(int)`), and fields are not modelled (none is exposed by
//! default). `ow.wrap(x)` is [`Bean::model`]; `getHashValue`/`exec` unwrap with [`beans::unwrap`].
//!
//! Ported 4 of 18 upstream methods; 4 pass: `testMethodsWithDefaultMemberAccessPolicy`,
//! `testFieldsWithDefaultMemberAccessPolicy`, `testGenericGetWithDefaultMemberAccessPolicy`, `testToString2` (its
//! `DefaultMemberAccessPolicy` iteration; the `LegacyDefaultMemberAccessPolicy` one is a policy customization).
//! Not ported (inventory §4): object-wrapper (custom, whitelist or legacy policies, `EXPOSE_ALL`, `exposeFields`,
//! statics and `?api`): `testExposeAllWithDefaultMemberAccessPolicy`, `testExposeAllWithCustomMemberAccessPolicy`,
//! `testExposeFieldsWithDefaultMemberAccessPolicy`, `testMethodsWithCustomMemberAccessPolicy`,
//! `testFieldsWithCustomMemberAccessPolicy`, `testGenericGetWithCustomMemberAccessPolicy`,
//! `testConstructorsWithCustomMemberAccessPolicy`, `testMemberAccessPolicyAndApiBI`,
//! `testMemberAccessPolicyAndNewBI`, `testMemberAccessPolicyAndStatics`, `testMemberAccessPolicyAndStatics2`,
//! `testToString1`; jvm (the `Thread` blacklist and constructor policy): `testBlacklistRuleWithDefaultMemberAccessPolicy`,
//! `testConstructorsWithDefaultMemberAccessPolicy`.

use freemarker::beans::{self, Bean, JClass, JavaValue};
use freemarker::model::{BooleanValue, Model, ModelError, SimpleNumber};
use freemarker::number::Number;

const PREFIX: &str = "freemarker.ext.beans.DefaultObjectWrapperMemberAccessPolicyTest$";

fn string(s: impl Into<String>) -> JavaValue {
    JavaValue::String(s.into())
}

/// `C`, `toString()` = `getClass().getSimpleName()`.
fn c() -> Model {
    let void = |_: &[JavaValue]| Ok(JavaValue::Null);
    Bean::new(format!("{PREFIX}C"), "C")
        .method("m1", &[], false, JClass::Object, void)
        .method("m2", &[], false, JClass::String, |_| Ok(string("m2()")))
        .method("m2", &[JClass::PrimInt], false, JClass::String, |a| {
            Ok(string(format!("m2({})", beans::java_to_string(&a[0])?)))
        })
        .method("m2", &[JClass::PrimBoolean], false, JClass::String, |a| {
            Ok(string(format!("m2({})", beans::java_to_string(&a[0])?)))
        })
        .method("m3", &[], false, JClass::String, |_| Ok(string("m3()")))
        .method("staticM", &[], false, JClass::String, |_| Ok(string("staticM()")))
        .getter("getX", JClass::String, || Ok(string("x")))
        .method("setX", &[JClass::String], false, JClass::Object, void)
        .method("wait", &[JClass::PrimInt], false, JClass::String, |a| {
            Ok(string(format!("safe wait({})", beans::java_to_string(&a[0])?)))
        })
        .method("M1", &[], false, JClass::Object, void)
        .model()
}

/// `CWithGenericGet`.
fn c_with_generic_get() -> Model {
    Bean::new(format!("{PREFIX}CWithGenericGet"), format!("{PREFIX}CWithGenericGet@6d06d69c"))
        .method("get", &[JClass::String], false, JClass::String, |a| {
            Ok(string(format!("get({})", beans::java_to_string(&a[0])?)))
        })
        .model()
}

fn get(obj_m: &Model, key: &str) -> Option<Model> {
    obj_m.as_hash().unwrap().get(key).ok().unwrap()
}

/// `getHashValue(ow, objM, key)`.
fn get_hash_value(obj_m: &Model, key: &str) -> String {
    beans::java_to_string(&beans::unwrap(get(obj_m, key).as_ref()).ok().unwrap()).ok().unwrap()
}

/// `exec(ow, objM, args...)`, the result unwrapped and as a string.
fn exec(m: Option<Model>, args: Vec<Model>) -> Result<String, ModelError> {
    let m = m.expect("not null");
    let m = m.as_method().expect("TemplateMethodModelEx");
    let r = m.exec(args.into_iter().map(Some).collect())?;
    beans::java_to_string(&beans::unwrap(r.as_ref())?)
}

#[test]
fn test_methods_with_default_member_access_policy() {
    let obj_m = c();

    assert!(get(&obj_m, "m1").is_some());
    assert_eq!("m2(true)", exec(get(&obj_m, "m2"), vec![BooleanValue::model(true)]).ok().unwrap());
    assert_eq!("staticM()", exec(get(&obj_m, "staticM"), vec![]).ok().unwrap());

    assert_eq!("x", get_hash_value(&obj_m, "x"));
    assert!(get(&obj_m, "getX").is_some());
    assert!(get(&obj_m, "setX").is_some());

    assert!(get(&obj_m, "notPublic").is_none());

    assert!(get(&obj_m, "notify").is_none());

    assert_eq!("safe wait(1)", exec(get(&obj_m, "wait"), vec![SimpleNumber::model(Number::Long(1))]).ok().unwrap());
    match exec(get(&obj_m, "wait"), vec![]) {
        // 0 arg overload is not visible, a it's "unsafe"
        Ok(_) => panic!("fail()"),
        Err(e) => assert!(e.message.contains("wait(int)"), "{}", e.message),
    }
}

#[test]
fn test_fields_with_default_member_access_policy() {
    let obj_m = c();
    // assertFieldsNotExposed(objM)
    assert!(get(&obj_m, "publicField1").is_none());
    assert!(get(&obj_m, "publicField2").is_none());
    // assertNonPublicFieldsNotExposed(objM)
    assert!(get(&obj_m, "nonPublicField1").is_none());
    assert!(get(&obj_m, "nonPublicField2").is_none());
    // Strangely, static fields are banned historically, while static methods aren't.
    assert!(get(&obj_m, "STATIC_FIELD").is_none());
}

#[test]
fn test_generic_get_with_default_member_access_policy() {
    let obj_m = c_with_generic_get();

    assert_eq!("get(x)", get_hash_value(&obj_m, "x"));
}

#[test]
fn test_to_string2() {
    // for policy in [DefaultMemberAccessPolicy.getInstance(VERSION_2_3_30)] (LegacyDefaultMemberAccessPolicy not ported)
    assert_eq!("C", c().as_scalar().unwrap().get_as_string().ok().unwrap().unwrap());
}
