//! `freemarker.core.EncodingOverrideTest` (`test/core/EncodingOverrideTest.java`): `<#ftl encoding=...>` overriding
//! the charset a template is read in, with the class's resources (`encodingOverride-*.ftl`, read unmodified from
//! `upstream/`).
//!
//! Ported 3 of 3 upstream methods; 3 pass.
//! The inventory left out `testCaseDiffCharset` ("needs default_encoding \"utf-8\" spelling Keycloak never sets"), but
//! `testReallyDiffCharset`, which it keeps, sets the same `"utf-8"` default, and the setting is freemarker-rs's
//! `Configuration::encoding`; so it is ported too.

use std::rc::Rc;

use freemarker::engine::{Configuration, DirLoader, LoadedTemplate};

use crate::monitored_template_loader::{new_configuration, process};
use crate::template_test::V_2_3_21;

#[test]
fn test_exact_marching_charset() {
    let cfg = create_config("UTF-8");
    let t = cfg.get_template("encodingOverride-UTF-8.ftl", None, None, true, false).unwrap().unwrap();
    assert_eq!(Some("UTF-8"), t.encoding.as_deref());
    check_tempate_output(&cfg, t);
}

#[test]
fn test_case_diff_charset() {
    let cfg = create_config("utf-8");
    let t = cfg.get_template("encodingOverride-UTF-8.ftl", None, None, true, false).unwrap().unwrap();
    assert_eq!(Some("utf-8"), t.encoding.as_deref());
    check_tempate_output(&cfg, t);
}

#[test]
fn test_really_diff_charset() {
    let cfg = create_config("utf-8");
    let t = cfg.get_template("encodingOverride-ISO-8859-1.ftl", None, None, true, false).unwrap().unwrap();
    assert_eq!(Some("ISO-8859-1"), t.encoding.as_deref());
    check_tempate_output(&cfg, t);
}

#[track_caller]
fn check_tempate_output(cfg: &Configuration, t: Rc<LoadedTemplate>) {
    assert_eq!("Béka", process(cfg, t).unwrap());
}

/// `new Configuration(VERSION_2_3_21)`, `setClassForTemplateLoading(EncodingOverrideTest.class, "")`,
/// `setDefaultEncoding(charset)`.
fn create_config(charset: &str) -> Configuration {
    let dir = crate::common::root().join("upstream/src/test/resources/freemarker/core");
    let mut cfg = new_configuration(V_2_3_21, Box::new(DirLoader(dir)));
    cfg.encoding = charset.into();
    cfg
}
