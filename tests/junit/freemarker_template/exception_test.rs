//! `freemarker.template.ExceptionTest` (`test/template/ExceptionTest.java`): the position a `TemplateException` and a
//! `ParseException` report (template name, source name found by localized lookup, line and column range) and their
//! messages naming the source.
//!
//! Ported 2 of 4 upstream methods; 2 pass.
//! Not ported: `testParseExceptionSerializable` and `testTemplateErrorSerializable` (jvm: Java object serialization of
//! the exceptions).
//! The `Configuration` with a `StringTemplateLoader` is [`TemplateTest::configuration`] (its locale is en_US, the
//! `Locale.US` the methods ask for).

use std::rc::Rc;

use freemarker::engine::Environment;
use freemarker::model::SimpleHash;

use crate::template_test::{TemplateTest, V_2_3_0, V_2_3_21};

#[test]
fn test_template_exception_location_information() {
    let mut t = TemplateTest::new(V_2_3_0);
    t.add_template("foo_en.ftl", "\n\nxxx${noSuchVariable}");
    let cfg = t.configuration();

    let us = freemarker::engine::numfmt::default_locale();
    let tmp = match cfg.get_template("foo.ftl", Some(&us), None, true, false) {
        Ok(Some(tmp)) => tmp,
        Ok(None) => unreachable!(),
        Err(e) => panic!("{}", e.error),
    };
    let e = match Environment::new(&cfg, tmp, Rc::new(SimpleHash::new())).process() {
        Ok(_) => panic!("fail()"),
        Err(e) => e,
    };
    let p = e.position.as_ref().expect("position");
    assert_eq!(p.template_name.as_deref(), Some("foo.ftl"));
    assert_eq!(p.template_source_name.as_deref(), Some("foo_en.ftl"));
    assert_eq!(p.line, 3);
    assert_eq!(p.column, 6);
    assert_eq!(p.end_line, 3);
    assert_eq!(p.end_column, 19);
    assert!(e.message.contains("foo_en.ftl"), "{}", e.message);
    assert!(e.message.contains("noSuchVariable"), "{}", e.message);
}

#[test]
fn test_parse_exception_location_information() {
    let mut t = TemplateTest::new(V_2_3_21);
    t.add_template("foo_en.ftl", "\n\nxxx<#noSuchDirective>");
    let cfg = t.configuration();

    let us = freemarker::engine::numfmt::default_locale();
    let e = match cfg.get_template("foo.ftl", Some(&us), None, true, false) {
        Ok(_) => panic!("fail()"),
        Err(e) => e.error,
    };
    assert_eq!(e.class, "freemarker.core.ParseException");
    let p = e.position.as_ref().expect("position");
    assert_eq!(p.template_name.as_deref(), Some("foo_en.ftl"));
    assert_eq!(p.line, 3);
    assert_eq!(p.column, 5);
    assert_eq!(p.end_line, 3);
    assert_eq!(p.end_column, 20);
    assert!(e.message.contains("foo_en.ftl"), "{}", e.message);
    assert!(e.message.contains("noSuchDirective"), "{}", e.message);
}
