//! Compares what freemarker-rs makes of templates with what FreeMarker 2.3.32 made of them under Keycloak's
//! configuration, as `generators/record_parse.py` recorded it in `tests/golden/<suite>.json`: `{"parsed": true}`, or
//! `{"error": "freemarker.core.ParseException: <getMessage()>"}`.

// Each test binary uses part of this module.
#![allow(dead_code)]

pub mod json_model;
pub mod overloaded_methods_2;
pub mod suite_models;
pub mod test_models;

use std::fs;
use std::path::Path;

use freemarker::lexer::{InterpolationSyntax, NamingConvention};
use freemarker::{ParserConfig, TagSyntax, parse};

pub fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Reads a template as Keycloak does: UTF-8, malformed input replaced.
pub fn read_template(path: &Path) -> String {
    let bytes =
        fs::read(path).unwrap_or_else(|e| panic!("{}: {e} (run `git submodule update --init`)", path.display()));
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `TestUtil.removeTxtCopyrightComment`.
pub fn remove_txt_copyright_comment(s: &str) -> String {
    if !s.starts_with("/*") {
        return s.to_string();
    }
    let Some(end) = s.find("*/") else { return s.to_string() };
    let mut end = end + 2;
    let b = s.as_bytes();
    if end < b.len() && (b[end] == b'\n' || b[end] == b'\r') {
        let c = b[end];
        end += 1;
        if c == b'\r' && end < b.len() && b[end] == b'\n' {
            end += 1;
        }
    }
    let comment = &s[..end];
    if comment.contains("copyright") || comment.contains("Copyright") { s[end..].to_string() } else { s.to_string() }
}

/// Keycloak's configuration for the template `name`, with the Configuration `settings` a case applies on top
/// (`cfg.setSetting(name, value)` in reference/Reference.java).
pub fn config(name: &str, settings: Option<&serde_json::Value>) -> ParserConfig {
    let mut cfg = ParserConfig::keycloak(name);
    let Some(settings) = settings.and_then(|s| s.as_object()) else { return cfg };
    for (k, v) in settings {
        let v = v.as_str().unwrap();
        match k.as_str() {
            "tag_syntax" => {
                cfg.tag_syntax = match v {
                    "auto_detect" => TagSyntax::AutoDetect,
                    "angle_bracket" => TagSyntax::AngleBracket,
                    "square_bracket" => TagSyntax::SquareBracket,
                    _ => panic!("tag_syntax {v}"),
                }
            }
            "interpolation_syntax" => {
                cfg.interpolation_syntax = match v {
                    "legacy" => InterpolationSyntax::Legacy,
                    "dollar" => InterpolationSyntax::Dollar,
                    "square_bracket" => InterpolationSyntax::SquareBracket,
                    _ => panic!("interpolation_syntax {v}"),
                }
            }
            "naming_convention" => {
                cfg.naming_convention = match v {
                    "auto_detect" => NamingConvention::AutoDetect,
                    "legacy" => NamingConvention::Legacy,
                    "camel_case" => NamingConvention::CamelCase,
                    _ => panic!("naming_convention {v}"),
                }
            }
            "incompatible_improvements" => {
                let parts: Vec<u32> = v.split('.').map(|p| p.parse().unwrap()).collect();
                cfg.incompatible_improvements = parts[0] * 1_000_000 + parts[1] * 1_000 + parts[2];
                // Configuration.getRecognizeStandardFileExtensions() follows incompatible_improvements.
                cfg.recognize_standard_file_extensions = cfg.incompatible_improvements >= 2_003_024;
            }
            "strict_syntax" => cfg.strict_syntax = v == "true",
            "whitespace_stripping" => cfg.whitespace_stripping = v == "true",
            _ => panic!("unsupported setting {k}"),
        }
    }
    cfg
}

/// Checks each `(key, template name, source, configuration)` against the golden entry `key`; returns the
/// mismatches.
pub fn check(suite: &str, cases: &[(String, String, String, ParserConfig)]) -> Vec<String> {
    let golden_path = root().join("tests/golden").join(format!("{suite}.json"));
    let golden: serde_json::Value = serde_json::from_str(&fs::read_to_string(&golden_path).unwrap()).unwrap();
    let golden = golden.as_object().unwrap();
    assert_eq!(golden.len(), cases.len(), "{suite}: the golden file and the cases differ in number");
    let mut failures = Vec::new();
    for (key, name, source, cfg) in cases {
        let expected = golden.get(key).unwrap_or_else(|| panic!("{suite}: no golden entry for {key}"));
        let actual = parse(source, Some(name), cfg);
        match (expected.get("parsed"), expected.get("error").and_then(|e| e.as_str()), actual) {
            (Some(_), _, Ok(_)) => {}
            (Some(_), _, Err(e)) => {
                failures.push(format!("{key}: FreeMarker parses it, freemarker-rs: {}", e.message()))
            }
            (None, Some(error), Ok(_)) => failures.push(format!("{key}: freemarker-rs parses it, FreeMarker: {error}")),
            (None, Some(error), Err(e)) => {
                let actual = format!("freemarker.core.ParseException: {}", e.message());
                if actual != error {
                    failures.push(format!("{key}:\n  expected: {error:?}\n  actual:   {actual:?}"));
                }
            }
            (None, None, _) => panic!("{suite}: malformed golden entry {key}"),
        }
    }
    failures
}

pub fn assert_no_failures(suite: &str, failures: Vec<String>) {
    assert!(failures.is_empty(), "{suite}: {} mismatches:\n{}", failures.len(), failures.join("\n"));
}
