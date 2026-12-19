//! Parse-error vectors: the inline templates of `tests/parse_errors.json` (written by
//! `generators/parse_error_cases.py`) fail with FreeMarker 2.3.32's message, line and column, or parse where it
//! parses them (`tests/golden/parse_errors.json`, recorded with the real JAR by `generators/record_parse.py`).

mod common;

use std::fs;

use common::{assert_no_failures, check};

#[test]
fn parse_errors_match_freemarker() {
    let cases: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(common::root().join("tests/parse_errors.json")).unwrap()).unwrap();
    let cases: Vec<_> = cases
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let name = c["name"].as_str().unwrap().to_string();
            let cfg = common::config(&name, c.get("settings"));
            (name.clone(), name, c["source"].as_str().unwrap().to_string(), cfg)
        })
        .collect();
    let failures = check("parse_errors", &cases);
    // The measured state for the CI log, out of every vector in tests/parse_errors.json.
    println!(
        "parse_errors: {}/{} as FreeMarker 2.3.32, {} differ",
        cases.len() - failures.len(),
        cases.len(),
        failures.len()
    );
    assert_no_failures("parse_errors", failures);
}
