//! Keycloak 26.5.3's built-in theme templates parse, as on Keycloak. `tests/keycloak-themes/` holds the 112 `.ftl`
//! files of `themes/src/main/resources/theme/` of keycloak/keycloak at tag 26.5.3
//! (a09588d41f2c94baf4729db5ef60521430c51cf8), copied verbatim (Apache License 2.0); the golden file
//! `tests/golden/keycloak.json` is FreeMarker 2.3.32's verdict under Keycloak's configuration
//! (`generators/record_parse.py keycloak`).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{assert_no_failures, check, read_template};

#[test]
fn keycloak_themes_parse_as_on_keycloak() {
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
    let base = common::root().join("tests/keycloak-themes");
    let mut files = Vec::new();
    walk(&base, &base, &mut files);
    files.sort();
    assert_eq!(files.len(), 112);
    let cases: Vec<_> = files
        .iter()
        .map(|f| {
            let name = f.file_name().unwrap().to_str().unwrap().to_string();
            let cfg = common::config(&name, None);
            (f.to_str().unwrap().to_string(), name, read_template(&base.join(f)), cfg)
        })
        .collect();
    assert_no_failures("keycloak", check("keycloak", &cases));
}
