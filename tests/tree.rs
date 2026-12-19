//! The element tree freemarker-rs builds equals FreeMarker 2.3.32's after the post-parse cleanup (white-space
//! stripping, `#t`/`#lt`/`#rt`, dropped and collapsed elements): element classes, nesting, source positions and the
//! text of every text block and comment, for every template of the parse goldens that parses
//! (`tests/golden/tree-<suite>.json`, recorded by `generators/record_tree.py`).

mod common;

use std::fs;
use std::path::Path;

use freemarker::{Element, ElementKind, parse};
use serde_json::{Value, json};

use common::{config, read_template, root};

fn class(kind: &ElementKind) -> &'static str {
    use ElementKind::*;
    match kind {
        Text { .. } => "TextBlock",
        Interpolation { .. } => "DollarVariable",
        NumericalInterpolation { .. } => "NumericalOutput",
        If => "IfBlock",
        Conditional { .. } => "ConditionalBlock",
        Attempt => "AttemptBlock",
        Recover => "RecoveryBlock",
        List { .. } => "IteratorBlock",
        ListElseContainer => "ListElseContainer",
        ElseOfList => "ElseOfList",
        Items { .. } => "Items",
        Sep => "Sep",
        Visit { .. } => "VisitNode",
        Recurse { .. } => "RecurseNode",
        Fallback => "FallbackInstruction",
        Break => "BreakInstruction",
        Continue => "ContinueInstruction",
        Return(_) => "ReturnInstruction",
        Stop(_) => "StopInstruction",
        Nested(_) => "BodyInstruction",
        Flush => "FlushInstruction",
        Trim { .. } => "TrimInstruction",
        Assignment { .. } => "Assignment",
        AssignmentInstruction { .. } => "AssignmentInstruction",
        BlockAssignment { .. } => "BlockAssignment",
        Include { .. } => "Include",
        Import { .. } => "LibraryLoad",
        Macro { .. } => "Macro",
        Compress => "CompressedBlock",
        UnifiedCall { .. } => "UnifiedCall",
        Comment(_) => "Comment",
        Transform { .. } => "TransformBlock",
        Switch { .. } => "SwitchBlock",
        Case { .. } => "Case",
        Escape { .. } => "EscapeBlock",
        NoEscape => "NoEscapeBlock",
        OutputFormatBlock { .. } => "OutputFormatBlock",
        AutoEsc => "AutoEscBlock",
        NoAutoEsc => "NoAutoEscBlock",
        Setting { .. } => "PropertySetting",
        MixedContent => "MixedContent",
    }
}

fn dump(e: &Element) -> Value {
    let text = match &e.kind {
        ElementKind::Text { text, .. } => text.clone(),
        ElementKind::Comment(text) => text.clone(),
        _ => String::new(),
    };
    let mut node = vec![
        json!(class(&e.kind)),
        json!(e.loc.begin_line),
        json!(e.loc.begin_column),
        json!(e.loc.end_line),
        json!(e.loc.end_column),
        json!(text),
    ];
    node.extend(e.children.iter().map(dump));
    Value::Array(node)
}

fn check_suite(suite: &str, source_of: impl Fn(&str) -> (String, String, Option<Value>)) {
    let golden: Value =
        serde_json::from_str(&fs::read_to_string(root().join(format!("tests/golden/tree-{suite}.json"))).unwrap())
            .unwrap();
    let mut failures = Vec::new();
    for (key, expected) in golden.as_object().unwrap() {
        let (name, source, settings) = source_of(key);
        let cfg = config(&name, settings.as_ref());
        match parse(&source, Some(&name), &cfg) {
            Err(e) => failures.push(format!("{key}: {}", e.message())),
            Ok(t) => {
                let actual = dump(&t.root);
                if actual != *expected {
                    failures.push(format!("{key}: tree differs\n  expected: {expected}\n  actual:   {actual}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{suite}: {} trees differ:\n{}", failures.len(), failures.join("\n"));
}

fn suite_dir() -> std::path::PathBuf {
    root().join("upstream/src/test/resources/freemarker/test/templatesuite/templates")
}

fn file_name(key: &str) -> String {
    Path::new(key).file_name().unwrap().to_str().unwrap().to_string()
}

#[test]
fn templatesuite_trees() {
    check_suite("templatesuite", |key| (file_name(key), read_template(&suite_dir().join(key)), None));
}

#[test]
fn templatesuite_plain_trees() {
    check_suite("templatesuite_plain", |key| (format!("{key}.plain"), read_template(&suite_dir().join(key)), None));
}

#[test]
fn keycloak_theme_trees() {
    check_suite("keycloak", |key| {
        (file_name(key), read_template(&root().join("tests/keycloak-themes").join(key)), None)
    });
}

#[test]
fn parse_error_case_trees() {
    let cases: Value =
        serde_json::from_str(&fs::read_to_string(root().join("tests/parse_errors.json")).unwrap()).unwrap();
    check_suite("parse_errors", |key| {
        let c = cases.as_array().unwrap().iter().find(|c| c["name"] == key).unwrap();
        (key.to_string(), c["source"].as_str().unwrap().to_string(), c.get("settings").cloned())
    });
}
