//! `freemarker.ext.beans.ErrorMessagesTest` (`test/ext/beans/ErrorMessagesTest.java`): the error messages of a POJO
//! wrapped by `BeansWrapper` at incompatible_improvements 2.3.0 (the POJO wrapping of Keycloak's
//! `DefaultObjectWrapper` 2.3.0): a getter that throws, and markup output passed to POJO methods.
//!
//! `TestBean` is described to [`freemarker::beans`] as a [`Bean`] with its public methods; `bw.wrap(new TestBean())`
//! is [`Bean::model`]. `void` methods return `null` here (their bodies are never reached: every call fails while
//! unwrapping its argument).
//!
//! Ported 2 of 2 upstream methods; 2 pass. `markupOutputParameter` loops over incompatible_improvements 2.3.0 and
//! 2.3.24; only the 2.3.0 pass is ported (inventory §4; freemarker-rs wraps POJOs as 2.3.0 does).

use std::rc::Rc;

use freemarker::ast::OutputFormat;
use freemarker::beans::{Bean, JClass, JavaValue};
use freemarker::model::{Model, ModelError};

const TEST_BEAN: &str = "freemarker.ext.beans.ErrorMessagesTest$TestBean";

fn test_bean() -> Model {
    let void = |_: &[JavaValue]| Ok(JavaValue::Null);
    let html_model = JClass::ModelClass("freemarker.core.TemplateHTMLOutputModel".into());
    Bean::new(TEST_BEAN, format!("{TEST_BEAN}@1b6d3586"))
        .getter("getFoo", JClass::String, || Err(ModelError::unchecked("java.lang.RuntimeException", "Dummy")))
        .method("m1", &[JClass::String], false, JClass::Object, void)
        .method("m2", &[JClass::Date], false, JClass::Object, void)
        .method("mOverloaded", &[JClass::String], false, JClass::Object, void)
        .method("mOverloaded", &[JClass::Date], false, JClass::Object, void)
        .method("mOverloaded2", &[JClass::Integer], false, JClass::Object, void)
        .method("mOverloaded2", &[JClass::Date], false, JClass::Object, void)
        .method("mOverloaded3", &[JClass::array_of(JClass::String)], true, JClass::Object, void)
        .method("mOverloaded3", &[JClass::Date], false, JClass::Object, void)
        .method("mOverloaded4", &[JClass::String], false, JClass::String, |a| Ok(a[0].clone()))
        .method("mOverloaded4", &[html_model], false, JClass::String, |a| match &a[0] {
            // s.getOutputFormat().getMarkupString(s)
            JavaValue::Model(m) => Ok(JavaValue::String(m.as_markup().unwrap().markup())),
            _ => unreachable!(),
        })
        .model()
}

fn exec(thm: &Model, name: &str, arg: Model) -> Result<Option<Model>, ModelError> {
    let m = thm.as_hash().unwrap().get(name).unwrap().unwrap();
    m.as_method().expect("TemplateMethodModelEx").exec(vec![Some(arg)])
}

/// The `try { ...; fail(); } catch (TemplateModelException e)` of a call that must throw.
fn expect_error(r: Result<Option<Model>, ModelError>) -> ModelError {
    match r {
        Ok(_) => panic!("fail()"),
        Err(e) => e,
    }
}

fn assert_contains_all(msg: &str, parts: &[&str]) {
    for p in parts {
        assert!(msg.contains(p), "{msg:?} should contain {p:?}");
    }
}

#[test]
fn getter_message() {
    let thm = test_bean();
    let thm = thm.as_hash().unwrap();

    match thm.get("foo") {
        Err(e) => {
            let msg = e.message;
            assert!(msg.contains("\"foo\""), "{msg}");
            assert!(msg.contains("existing sub-variable"), "{msg}");
        }
        Ok(_) => {}
    }
    assert!(thm.get("bar").unwrap().is_none());
}

#[test]
fn markup_output_parameter() {
    let html: Model = Rc::new(OutputFormat::Html.from_markup("<p>a"));

    // for ici in [VERSION_2_3_0] (VERSION_2_3_24 not ported)
    let thm = test_bean();

    {
        let e = expect_error(exec(&thm, "m1", html.clone()));
        assert_contains_all(&e.message, &["String", "convert", "markup_output", "Tip:", "?markup_string"]);
    }

    {
        let e = expect_error(exec(&thm, "m2", html.clone()));
        assert_contains_all(&e.message, &["Date", "convert", "markup_output"]);
        assert!(!e.message.contains("?markup_string"), "{}", e.message);
    }

    for method_name in ["mOverloaded", "mOverloaded3"] {
        let e = expect_error(exec(&thm, method_name, html.clone()));
        assert_contains_all(
            &e.message,
            &["No compatible overloaded", "String", "markup_output", "Tip:", "?markup_string"],
        );
    }

    {
        let e = expect_error(exec(&thm, "mOverloaded2", html.clone()));
        assert_contains_all(&e.message, &["No compatible overloaded", "Integer", "markup_output"]);
        assert!(!e.message.contains("?markup_string"), "{}", e.message);
    }

    {
        let r = exec(&thm, "mOverloaded4", html.clone()).unwrap().unwrap();
        let r = r.as_scalar().unwrap().get_as_string().unwrap().unwrap();
        assert_eq!("<p>a", r);
    }
}
