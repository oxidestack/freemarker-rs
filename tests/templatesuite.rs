//! Upstream's template suite (`upstream/src/test/resources/freemarker/test/templatesuite/`): every template parses
//! in freemarker-rs exactly when it parses in FreeMarker 2.3.32, with the same message when it doesn't, both under
//! Keycloak's configuration for a `.ftl` name (HTML auto-escaping) and with the output format left undefined.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{assert_no_failures, check, read_template};

fn suite() -> PathBuf {
    common::root().join("upstream/src/test/resources/freemarker/test/templatesuite")
}

fn templates() -> Vec<PathBuf> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, base, out);
            } else if p.extension().is_some_and(|x| x == "ftl") {
                out.push(p.strip_prefix(base).unwrap().to_path_buf());
            }
        }
    }
    let base = suite().join("templates");
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out.sort();
    out
}

/// The measured state for the CI log: how many templates parse (or fail to parse, with the same message) as in
/// FreeMarker 2.3.32, out of every `.ftl` file of the suite.
fn tally(suite: &str, total: usize, differ: usize) {
    println!("{suite}: {}/{total} as FreeMarker 2.3.32, {differ} differ", total - differ);
}

#[test]
fn templatesuite_is_readable() {
    let suite = suite();
    let testcases = fs::read_to_string(suite.join("testcases.xml"))
        .unwrap_or_else(|e| panic!("{}: {e} (run `git submodule update --init`)", suite.display()));
    assert!(testcases.contains("<testCases>"), "testcases.xml has no <testCases> element");
    // Every test case the suite names has its template, as upstream's TemplateTestSuite resolves it: `template`
    // defaults to the name before `[#endTN]`, plus `.ftl`.
    for case in testcases.split("<testCase ").skip(1) {
        let attr = |name: &str| {
            let start = case.find(&format!("{name}=\""))? + name.len() + 2;
            Some(case[start..start + case[start..].find('"')?].to_string())
        };
        let name = attr("name").expect("testCase without a name");
        let template = attr("template").unwrap_or_else(|| format!("{}.ftl", name.split("[#endTN]").next().unwrap()));
        assert!(suite.join("templates").join(&template).is_file(), "test case {name}: no template {template}");
    }
}

#[test]
fn templatesuite_parses_as_freemarker_does() {
    let base = suite().join("templates");
    let cases: Vec<_> = templates()
        .iter()
        .map(|f| {
            let name = f.file_name().unwrap().to_str().unwrap().to_string();
            let cfg = common::config(&name, None);
            (f.to_str().unwrap().to_string(), name, read_template(&base.join(f)), cfg)
        })
        .collect();
    let failures = check("templatesuite", &cases);
    tally("templatesuite parse (.ftl, HTML output format)", cases.len(), failures.len());
    assert_no_failures("templatesuite", failures);
}

#[test]
fn templatesuite_parses_as_freemarker_does_without_html_output_format() {
    let base = suite().join("templates");
    let cases: Vec<_> = templates()
        .iter()
        .map(|f| {
            let key = f.to_str().unwrap().to_string();
            let name = format!("{key}.plain");
            let cfg = common::config(&name, None);
            (key.clone(), name, read_template(&base.join(f)), cfg)
        })
        .collect();
    let failures = check("templatesuite_plain", &cases);
    tally("templatesuite parse (no output format)", cases.len(), failures.len());
    assert_no_failures("templatesuite_plain", failures);
}
