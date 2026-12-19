//! Renders the cases of every suite under `tests/render/` (see `generators/record_render.py`) with freemarker-rs
//! under Keycloak's configuration and compares each with what FreeMarker 2.3.32 rendered, recorded in
//! `tests/golden/render-<suite>.json`: the same output, or the same exception class and `getMessage()`.

mod common;

use std::collections::HashMap;
use std::fs;

use common::json_model::{Json, convert, parse_json};
use freemarker::engine::{Configuration, DirLoader, MapLoader, MultiLoader, NamedLoader, TemplateLoader};
use freemarker::model::SimpleHash;

fn run_suite(suite: &str) -> Vec<String> {
    let root = common::root();
    let cases = parse_json(&fs::read_to_string(root.join("tests/render").join(format!("{suite}.json"))).unwrap());
    let golden =
        parse_json(&fs::read_to_string(root.join("tests/golden").join(format!("render-{suite}.json"))).unwrap());
    let mut failures = Vec::new();
    for case in cases.as_array().unwrap() {
        let name = case.get("name").and_then(Json::as_str).unwrap();
        let template = case.get("template").and_then(Json::as_str).unwrap();
        let mut loaders: Vec<Box<dyn TemplateLoader>> = Vec::new();
        // Reference.java's loaders, with the `toString()` they have there (identity hash codes masked below).
        let dir_loader = |l: Box<dyn TemplateLoader>| -> Box<dyn TemplateLoader> {
            Box::new(NamedLoader(l, "Reference$DirectoryTemplateLoader@0".into()))
        };
        if let Some(src) = case.get("source").and_then(Json::as_str) {
            loaders.push(dir_loader(Box::new(MapLoader(HashMap::from([(template.to_string(), src.to_string())])))));
        }
        if let Some(dir) = case.get("dir").and_then(Json::as_str) {
            loaders.push(dir_loader(Box::new(DirLoader(root.join(dir)))));
        }
        let loader: Box<dyn TemplateLoader> =
            if loaders.len() == 1 { loaders.pop().unwrap() } else { Box::new(MultiLoader(loaders)) };
        let mut cfg = Configuration::keycloak(loader);
        // Upstream's test models, which reference.sh puts on the class path.
        common::test_models::register(&mut cfg);
        // Reference.java's `cfg.setSetting(name, value)` for the settings the cases use.
        if let Some(Json::Obj(settings)) = case.get("settings") {
            for (k, v) in settings {
                let v = v.as_str().unwrap().to_string();
                match k.as_str() {
                    "locale" => cfg.locale = freemarker::engine::numfmt::deduce_locale(&v),
                    "number_format" => cfg.number_format = v,
                    "output_encoding" => cfg.output_encoding = Some(v),
                    "url_escaping_charset" => cfg.url_escaping_charset = Some(v),
                    // DefaultObjectWrapper at 2.3.20 with sorted methods: the wrapper freemarker-rs has (2.3.20
                    // behaves as 2.3.0), the method order is OverloadedMethods2Model's argument.
                    "object_wrapper"
                        if v == "freemarker.ext.beans.DefaultObjectWrapperInc2003020"
                            || v == "freemarker.ext.beans.DefaultObjectWrapperDesc2003020" => {}
                    other => panic!("{suite}/{name}: setting {other} is not applied by tests/render.rs"),
                }
            }
        }
        let model = match case.get("model") {
            Some(m) => convert(m).unwrap(),
            None => std::rc::Rc::new(SimpleHash::new()),
        };
        let expected = golden.get(name).unwrap_or_else(|| panic!("{suite}: no golden entry for {name}"));
        let actual = cfg.process(template, model);
        match (expected.get("output").and_then(Json::as_str), expected.get("error").and_then(Json::as_str), actual) {
            (Some(o), _, Ok(a)) if o == a => {}
            (None, Some(e), Err(a)) if mask(e) == mask(&format!("{}: {}", a.class, a.message)) => {}
            (o, e, a) => failures.push(format!(
                "{name}:\n  expected: {:?}\n  actual:   {:?}",
                o.or(e),
                match a {
                    Ok(s) => s,
                    Err(e) => format!("{}: {}", e.class, e.message),
                }
            )),
        }
    }
    failures
}

/// Masks Java identity hash codes (`Reference$DirectoryTemplateLoader@1b6d3586`, `freemarker.core.Environment@f0c8a99`),
/// which change from run to run.
fn mask(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    let next = |r: &str| {
        ["TemplateLoader@", "freemarker.core.Environment@"].iter().filter_map(|m| r.find(m).map(|i| i + m.len())).min()
    };
    while let Some(j) = next(rest) {
        out.push_str(&rest[..j]);
        out.push_str("<hash>");
        rest = rest[j..].trim_start_matches(|c: char| c.is_ascii_hexdigit());
    }
    out.push_str(rest);
    out
}

/// Cases that still render differently from FreeMarker 2.3.32 in Keycloak's JVM, each with the reason (a pin like
/// `tests/templatesuite_render.txt`'s `fail` lines: a listed case that starts matching fails the test until it is
/// removed from here).
const KNOWN_DIFFERENCES: &[(&str, &str, &str)] = &[
    (
        "dynamic",
        "err-new-not-template-model",
        "freemarker-rs has no JVM class path: ?new of a Java class that exists but is no TemplateModel \
         (java.lang.String) fails as a missing class does (ClassNotFoundException), not with \"does not implement \
         TemplateModel\"",
    ),
    (
        "locales",
        "dates-text-in-he",
        "java-compat-rs carries date data for the JDK locales of Keycloak's theme languages, English and French only: \
         text fields and styles in another language the JDK has (Hebrew) fail as not supported",
    ),
    (
        "locales",
        "dates-style-in-th-TH",
        "the JDK gives th_TH a Buddhist calendar (years counted from 543 BC), which java-compat-rs does not have, so \
         its text fields and styles fail as not supported",
    ),
];

fn check(suite: &str) {
    let mut failures = run_suite(suite);
    for (s, case, _why) in KNOWN_DIFFERENCES.iter().filter(|(s, _, _)| *s == suite) {
        let prefix = format!("{case}:\n");
        match failures.iter().position(|f| f.starts_with(&prefix)) {
            Some(i) => {
                failures.remove(i);
            }
            None => failures.push(format!("{case} matches FreeMarker now; remove it from KNOWN_DIFFERENCES ({s})")),
        }
    }
    assert!(failures.is_empty(), "{suite}: {} mismatches:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn basics() {
    check("basics");
}

#[test]
fn errors() {
    check("errors");
}

#[test]
fn keycloak() {
    check("keycloak");
}

#[test]
fn dates() {
    check("dates");
}

#[test]
fn regexps() {
    check("regexps");
}

#[test]
fn dynamic() {
    check("dynamic");
}

#[test]
fn locales() {
    check("locales");
}

#[test]
fn constructs() {
    check("constructs");
}

#[test]
fn overloaded2() {
    check("overloaded2");
}
