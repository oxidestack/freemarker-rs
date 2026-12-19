//! `freemarker.ext.beans.GetPropertyNameFromReaderMethodNameTest`
//! (`test/ext/beans/GetPropertyNameFromReaderMethodNameTest.java`): `_MethodUtil.getBeanPropertyNameFromReaderMethodName`,
//! which decides the property names templates see on a bean, as a unit test of its Rust port.
//!
//! Ported 1 of 1 upstream methods; 1 passes. `String.class` is [`JClass::String`], `boolean.class`
//! [`JClass::PrimBoolean`], `Boolean.class` [`JClass::Boolean`].

use freemarker::beans::{JClass, bean_property_name_from_reader_method_name as get};

#[test]
fn test() {
    use JClass::{Boolean, PrimBoolean, String};

    assert_eq!(Some("foo".into()), get("getFoo", &String));
    assert_eq!(Some("fo".into()), get("getFo", &String));
    assert_eq!(Some("f".into()), get("getF", &String));

    assert_eq!(Some("FO".into()), get("getFO", &String));
    assert_eq!(Some("FOo".into()), get("getFOo", &String));
    assert_eq!(Some("FOO".into()), get("getFOO", &String));
    assert_eq!(Some("fooBar".into()), get("getFooBar", &String));
    assert_eq!(Some("FOoBar".into()), get("getFOoBar", &String));

    assert_eq!(Some("foo".into()), get("getFoo", &PrimBoolean));
    assert_eq!(Some("foo".into()), get("isFoo", &PrimBoolean));
    assert_eq!(None, get("isFoo", &Boolean));
    assert_eq!(None, get("isFoo", &String));
    assert_eq!(Some("f".into()), get("isF", &PrimBoolean));

    assert_eq!(Some("foo".into()), get("getfoo", &String));
    assert_eq!(Some("fo".into()), get("getfo", &String));
    assert_eq!(Some("f".into()), get("getf", &String));
    assert_eq!(Some("_f".into()), get("get_f", &String));
    assert_eq!(Some("_F".into()), get("get_F", &String));
    assert_eq!(Some("_".into()), get("get_", &String));
    assert_eq!(Some("1f".into()), get("get1f", &String));
    assert_eq!(Some("1".into()), get("get1", &String));
    assert_eq!(Some("1F".into()), get("get1F", &String));
    assert_eq!(Some("foo".into()), get("isfoo", &PrimBoolean));

    assert_eq!(None, get("get", &String));
    assert_eq!(None, get("is", &PrimBoolean));
    assert_eq!(None, get("f", &String));
}
