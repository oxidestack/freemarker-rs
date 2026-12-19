//! `freemarker.cache.TemplateNameFormatTest` (`test/cache/TemplateNameFormatTest.java`): `TemplateNameFormat`, how
//! `#include`/`#import` names are resolved and normalized.
//!
//! Ported 4 of 5 upstream methods; 4 pass.
//! `testBackslashNotSpecialWith23` goes through `Configuration::get_template` and `freemarker.test.MonitoredTemplateLoader`.
//! Each ported method keeps only its `TemplateNameFormat.DEFAULT_2_3_0` assertions (the format of every
//! incompatible_improvements below 2.4.0, Keycloak's 2.3.0 among them): the loops over both formats run their
//! `DEFAULT_2_3_0` iteration, `assertEqualsOn23AndOn24` and `assertNormRBNameEqualsOn23ButThrowsBackOutExcOn24` check
//! their 2.3 half, and the `DEFAULT_2_4_0`-only blocks ("Scheme names in 2.4 format only", "New kind of scheme
//! handling", "Illegal use a of ':'", the 2.4 `rootBasedNameToAbsoluteName` rows) are left out.
//! Not ported (inventory: java-config, `template_name_format` = `DEFAULT_2_4_0`, which Keycloak never sets and a
//! template cannot set): `testBackslashNotAllowedWith24`.

use crate::monitored_template_loader::{MonitoredTemplateLoader, locale, new_configuration};
use crate::template_test::V_2_3_22;
use freemarker::engine::template_name::{
    MalformedTemplateName, normalize_root_based_name, root_based_name_to_absolute_name, to_root_based_name,
};

/// `TemplateNameFormat.DEFAULT_2_3_0`, the only format ported: its methods.
struct Tnf;

impl Tnf {
    fn to_root_based_name(&self, base_name: &str, target_name: &str) -> String {
        to_root_based_name(base_name, target_name)
    }
    fn normalize_root_based_name(&self, name: &str) -> Result<String, MalformedTemplateName> {
        normalize_root_based_name(name)
    }
    fn root_based_name_to_absolute_name(&self, name: &str) -> String {
        root_based_name_to_absolute_name(name)
    }
}

const DEFAULT_2_3_0: Tnf = Tnf;

#[test]
fn test_to_root_based_name() {
    // Path that are treated the same both in 2.3 and 2.4 format:
    for tnf in [DEFAULT_2_3_0] {
        // Relative paths:
        // - No scheme:
        assert_eq!("a/b", tnf.to_root_based_name("a/", "b"));
        assert_eq!("/a/b", tnf.to_root_based_name("/a/", "b"));
        assert_eq!("a/b", tnf.to_root_based_name("a/f", "b"));
        assert_eq!("/a/b", tnf.to_root_based_name("/a/f", "b"));
        // - Scheme:
        assert_eq!("s://a/b", tnf.to_root_based_name("s://a/", "b"));
        assert_eq!("s:///a/b", tnf.to_root_based_name("s:///a/", "b"));
        assert_eq!("s://a/b", tnf.to_root_based_name("s://a/f", "b"));
        assert_eq!("s:///a/b", tnf.to_root_based_name("s:///a/f", "b"));
        assert_eq!("s://b", tnf.to_root_based_name("s://f", "b"));
        assert_eq!("s:///b", tnf.to_root_based_name("s:///f", "b"));

        // Absolute paths:
        // - No scheme:
        assert_eq!("b", tnf.to_root_based_name("a/", "/b"));
        assert_eq!("b", tnf.to_root_based_name("/a/", "/b"));
        assert_eq!("b", tnf.to_root_based_name("a/s:/f/", "/b"));
        // - Scheme:
        assert_eq!("s://b", tnf.to_root_based_name("s://x/", "/b"));
        assert_eq!("s://b", tnf.to_root_based_name("s:///x/", "/b"));

        // Schemed absolute paths:
        assert_eq!("s://b", tnf.to_root_based_name("a/", "s://b"));
        assert_eq!("s://b", tnf.to_root_based_name("i://a/", "s://b"));
    }

    // Scheme names in 2.3 format only:
    {
        let tnf = DEFAULT_2_3_0;
        assert_eq!("a/s://b", tnf.to_root_based_name("a/s://f/", "/b"));
    }
}

#[test]
fn test_normalize_root_based_name() {
    // Normalizations that are the same in legacy and modern format:
    for tnf in [DEFAULT_2_3_0] {
        assert_eq!("", tnf.normalize_root_based_name("").unwrap());
        for lead in ["", "/"] {
            assert_eq!("foo", tnf.normalize_root_based_name(&format!("{lead}foo")).unwrap());
            assert_eq!("foo", tnf.normalize_root_based_name(&format!("{lead}./foo")).unwrap());
            assert_eq!("foo", tnf.normalize_root_based_name(&format!("{lead}./././foo")).unwrap());
            assert_eq!("foo", tnf.normalize_root_based_name(&format!("{lead}bar/../foo")).unwrap());
            assert_eq!("a/b/", tnf.normalize_root_based_name("a/b/").unwrap());
            assert_eq!("a/", tnf.normalize_root_based_name("a/b/../").unwrap());
            assert_eq!("a/c../..d/e*/*f", tnf.normalize_root_based_name("a/c../..d/e*/*f").unwrap());
            assert_eq!("", tnf.normalize_root_based_name("").unwrap());
            assert_eq!("foo/bar/*", tnf.normalize_root_based_name("foo/bar/*").unwrap());
            assert_eq!("schema://", tnf.normalize_root_based_name("schema://").unwrap());

            assert_throws_with_backing_out_exception(&format!("{lead}bar/../../x/foo"), &tnf);
            assert_throws_with_backing_out_exception(&format!("{lead}../x"), &tnf);
            assert_throws_with_backing_out_exception(&format!("{lead}../../../x"), &tnf);
            assert_throws_with_backing_out_exception(&format!("{lead}../../../x"), &tnf);
            assert_throws_with_backing_out_exception("x://../../../foo", &tnf);

            {
                let name = format!("{lead}foo\u{0000}");
                match tnf.normalize_root_based_name(&name) {
                    Ok(r) => panic!("fail: {r:?}"),
                    Err(e) => {
                        assert_eq!(name, e.template_name);
                        assert!(e.malformedness_description.to_lowercase().contains("null character"));
                    }
                }
            }
        }
    }

    // ".." and "."
    assert_equals_on_23_and_on_24("bar/foo", "foo", "bar/./../foo");

    // Even number of leading ".."-s bug:
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("foo", "../../foo");
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("foo", "../../../../foo");

    // ".." and "*"
    assert_equals_on_23_and_on_24("a/b/foo", "a/*/foo", "a/b/*/../foo");
    //
    assert_equals_on_23_and_on_24("a/foo", "foo", "a/b/*/../../foo");
    //
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("foo", "a/b/*/../../../foo");
    //
    assert_equals_on_23_and_on_24("a/b/*/foo", "a/*/foo", "a/b/*/*/../foo");
    //
    assert_equals_on_23_and_on_24("a/b/*/c/foo", "a/b/*/foo", "a/b/*/c/*/../foo");
    //
    assert_equals_on_23_and_on_24("a/b/*/c/foo", "a/b/*/foo", "a/b/*/c/d/*/../../foo");
    //
    assert_equals_on_23_and_on_24("a/*//b/*/c/foo", "a/*/b/*/foo", "a/*//b/*/c/d/*/../../foo");
    //
    assert_equals_on_23_and_on_24("*", "", "a/../*");
    //
    assert_equals_on_23_and_on_24("*/", "", "a/../*/");

    // ".." and "scheme"
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("x:/foo", "x://../foo");
    //
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("foo", "x://../../foo");
    //
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("x:../foo", "x:../foo");
    //
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("foo", "x:../../foo");

    // Tricky cases with terminating "/":
    assert_equals_on_23_and_on_24("/", "", "/");
    // Terminating "/.." (produces terminating "/"):
    assert_equals_on_23_and_on_24("foo/bar/..", "foo/", "foo/bar/..");
    // Terminating "/." (produces terminating "/"):
    assert_equals_on_23_and_on_24("foo/bar/.", "foo/bar/", "foo/bar/.");

    // Lonely "."
    assert_equals_on_23_and_on_24(".", "", ".");
    // Lonely ".."
    assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24("..", "..");
    // Lonely "*"

    // Eliminating redundant "//":
    assert_equals_on_23_and_on_24("foo//bar", "foo/bar", "foo//bar");
    //
    assert_equals_on_23_and_on_24(
        "///foo//bar///baaz////wombat",
        "foo/bar/baaz/wombat",
        "////foo//bar///baaz////wombat",
    );
    //
    assert_equals_on_23_and_on_24("scheme://foo", "scheme://foo", "scheme://foo");
    //
    assert_equals_on_23_and_on_24("scheme://foo//x/y", "scheme://foo/x/y", "scheme://foo//x/y");
    //
    assert_equals_on_23_and_on_24("scheme:///foo", "scheme://foo", "scheme:///foo");
    //
    assert_equals_on_23_and_on_24("scheme:////foo", "scheme://foo", "scheme:////foo");

    // Eliminating redundant "*"-s:
    assert_equals_on_23_and_on_24("a/*/*/b", "a/*/b", "a/*/*/b");
    //
    assert_equals_on_23_and_on_24("a/*/*/*/b", "a/*/b", "a/*/*/*/b");
    //
    assert_equals_on_23_and_on_24("*/*/b", "b", "*/*/b");
    //
    assert_equals_on_23_and_on_24("*/*/b", "b", "/*/*/b");
    //
    assert_equals_on_23_and_on_24("b/*/*", "b/*", "b/*/*");
    //
    assert_equals_on_23_and_on_24("b/*/*/*", "b/*", "b/*/*/*");
    //
    assert_equals_on_23_and_on_24("*/a/*/b/*/*/c", "a/*/b/*/c", "*/a/*/b/*/*/c");
}

#[test]
fn test_root_based_name_to_absolute_name() {
    for tnf in [DEFAULT_2_3_0] {
        assert_eq!("/foo/bar", tnf.root_based_name_to_absolute_name("foo/bar"));
        assert_eq!("scheme://foo/bar", tnf.root_based_name_to_absolute_name("scheme://foo/bar"));
        assert_eq!("/foo/bar", tnf.root_based_name_to_absolute_name("/foo/bar"));
    }

    assert_eq!("a/b://c/d", DEFAULT_2_3_0.root_based_name_to_absolute_name("a/b://c/d"));

    assert_eq!("/b:/c/d", DEFAULT_2_3_0.root_based_name_to_absolute_name("b:/c/d"));
    assert_eq!("/b:c/d", DEFAULT_2_3_0.root_based_name_to_absolute_name("b:c/d"));
}

#[test]
fn test_backslash_not_special_with_23() {
    let tl = MonitoredTemplateLoader::new();
    tl.put_template("foo\\bar.ftl", "");
    let cfg = new_configuration(V_2_3_22, Box::new(tl.clone()));
    let us = locale("en", "US", "");

    {
        let name = "foo\\bar.ftl";

        let t = cfg.get_template(name, Some(&us), None, true, false).unwrap().unwrap();
        assert_eq!(name, t.name);
        assert_eq!(Some(name), t.source_name());
        assert_eq!(vec!["foo\\bar_en_US.ftl", "foo\\bar_en.ftl", name], tl.get_names_searched());
        tl.clear_events();
    }

    match cfg.get_template("foo\\missing.ftl", Some(&us), None, true, false) {
        Ok(_) => panic!("fail"),
        Err(e) => {
            assert_eq!("freemarker.template.TemplateNotFoundException", e.error.class);
            assert_eq!(Some("foo\\missing.ftl"), e.template_name.as_deref());
            assert_eq!(
                vec!["foo\\missing_en_US.ftl", "foo\\missing_en.ftl", "foo\\missing.ftl"],
                tl.get_names_searched()
            );
            tl.clear_events();
        }
    }

    {
        let name = "foo/bar\\..\\bar.ftl";
        match cfg.get_template(name, Some(&us), None, true, false) {
            Ok(_) => panic!("fail"),
            Err(e) => {
                assert_eq!("freemarker.template.TemplateNotFoundException", e.error.class);
                assert_eq!(Some(name), e.template_name.as_deref());
            }
        }
    }
}

/// `assertEqualsOn23AndOn24`: its `DEFAULT_2_3_0` half (`expected24` is the unported format's).
#[track_caller]
fn assert_equals_on_23_and_on_24(expected23: &str, _expected24: &str, name: &str) {
    assert_eq!(expected23, DEFAULT_2_3_0.normalize_root_based_name(name).unwrap());
}

/// `assertNormRBNameEqualsOn23ButThrowsBackOutExcOn24`: its `DEFAULT_2_3_0` half.
#[track_caller]
fn assert_norm_rb_name_equals_on_23_but_throws_back_out_exc_on_24(expected23: &str, name: &str) {
    assert_eq!(expected23, DEFAULT_2_3_0.normalize_root_based_name(name).unwrap());
}

/// `assertThrowsWithBackingOutException`.
#[track_caller]
fn assert_throws_with_backing_out_exception(name: &str, tnf: &Tnf) {
    match tnf.normalize_root_based_name(name) {
        Ok(r) => panic!("fail: {name} normalized to {r:?}"),
        Err(e) => {
            assert_eq!(name, e.template_name);
            assert_backing_out_from_root_exception(&e);
        }
    }
}

/// `assertBackingOutFromRootException`: `containsStringIgnoringCase("backing out")` on `getMessage()`.
#[track_caller]
fn assert_backing_out_from_root_exception(e: &MalformedTemplateName) {
    assert!(e.message().to_lowercase().contains("backing out"), "{}", e.message());
}
