//! `freemarker.core.GetOptionalTemplateTest` (`test/core/GetOptionalTemplateTest.java`): `.get_optional_template`
//! (`.getOptionalTemplate`), its `exists`, `include` and `import`, its `parse` and `encoding` options, relative and
//! absolute paths, and its argument errors.
//!
//! Ported 7 of 7 upstream methods; 7 pass.
//! The configuration's `MultiTemplateLoader(StringTemplateLoader, ByteArrayTemplateLoader)` is the helper's string
//! loader followed by [`ByteArrayTemplateLoader`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use freemarker::engine::TemplateLoader;

use crate::template_test::TemplateTest;

/// `freemarker.cache.ByteArrayTemplateLoader`: templates as bytes, decoded in the encoding asked for.
#[derive(Clone, Default)]
struct ByteArrayTemplateLoader(Rc<RefCell<HashMap<String, Vec<u8>>>>);

impl ByteArrayTemplateLoader {
    /// `putTemplate(name, templateContent)`.
    fn put_template(&self, name: &str, content: Vec<u8>) {
        self.0.borrow_mut().insert(name.into(), content);
    }
}

impl TemplateLoader for ByteArrayTemplateLoader {
    fn load(&self, name: &str) -> Option<String> {
        self.0.borrow().get(name).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    fn find(&self, name: &str) -> bool {
        self.0.borrow().contains_key(name)
    }
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        let b = self.0.borrow().get(name)?.clone();
        Some(freemarker::engine::url::java_new_string(&b, encoding).ok_or_else(|| encoding.to_string()))
    }
}

/// `String.getBytes(StandardCharsets.UTF_16BE)`.
fn utf_16be(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

/// `createConfiguration()`, and the test's `byteArrayTemplateLoader`.
fn template_test() -> (TemplateTest, ByteArrayTemplateLoader) {
    let byte_array_template_loader = ByteArrayTemplateLoader::default();
    let mut t = TemplateTest::default();
    t.extra_loader = Some(Rc::new(byte_array_template_loader.clone()));
    (t, byte_array_template_loader)
}

#[test]
fn test_basics_when_template_exists() {
    let (mut t, _) = template_test();
    t.add_template("inc.ftl", "<#assign x = (x!0) + 1>inc ${x}");
    t.assert_output(
        &[
            "<#assign t = .getOptionalTemplate('inc.ftl')>",
            "Exists: ${t.exists?c}; ",
            "Include: <@t.include />, <@t.include />; ",
            "Import: <#assign ns1 = t.import()><#assign ns2 = t.import()>${ns1.x}, ${ns2.x}; ",
            "Aliased: <#assign x = 9 in ns1>${ns1.x}, ${ns2.x}, <#import 'inc.ftl' as ns3>${ns3.x}",
        ]
        .concat(),
        &["Exists: true; ", "Include: inc 1, inc 2; ", "Import: 1, 1; ", "Aliased: 9, 9, 9"].concat(),
    );
}

#[test]
fn test_basics_when_template_is_missing() {
    let (t, _) = template_test();
    t.assert_output(
        &[
            "<#assign t = .getOptionalTemplate('missing.ftl')>",
            "Exists: ${t.exists?c}; ",
            "Include: ${t.include???c}; ",
            "Import: ${t.import???c}",
        ]
        .concat(),
        &["Exists: false; ", "Include: false; ", "Import: false"].concat(),
    );
}

#[test]
fn test_options() {
    let (mut t, byte_array_template_loader) = template_test();
    t.add_template("inc.ftl", "${1}");
    t.assert_output(
        &["<#assign t = .getOptionalTemplate('inc.ftl', { 'parse': false })>", "<@t.include />"].concat(),
        "${1}",
    );
    t.assert_output(&["<#assign t = .getOptionalTemplate('inc.ftl')>", "<@t.include />"].concat(), "1");
    t.assert_output(&["<#assign t = .getOptionalTemplate('inc.ftl', {})>", "<@t.include />"].concat(), "1");

    byte_array_template_loader.put_template("inc-u16.ftl", utf_16be("foo"));
    t.assert_output(
        &["<#assign t = .getOptionalTemplate('inc-u16.ftl', { 'encoding': 'utf-16be' })>", "<@t.include />"].concat(),
        "foo",
    );
    t.assert_output(
        &["<#assign t = .getOptionalTemplate('inc-u16.ftl')>", "<@t.include />"].concat(),
        "\u{0000}f\u{0000}o\u{0000}o",
    );

    byte_array_template_loader.put_template("inc-u16.ftl", utf_16be("foo${1}"));
    t.assert_output(
        &[
            "<#assign t = .getOptionalTemplate('inc-u16.ftl', { 'parse': false, 'encoding': 'utf-16be' })>",
            "<@t.include />",
        ]
        .concat(),
        "foo${1}",
    );
}

#[test]
fn test_relative_and_absolute_path() {
    let (mut t, _) = template_test();
    t.add_template("lib/inc.ftl", "included");

    t.add_template("test1.ftl", "<@.getOptionalTemplate('lib/inc.ftl').include />");
    t.assert_output_for_named("test1.ftl", "included");

    t.add_template("lib/test2.ftl", "<@.getOptionalTemplate('/lib/inc.ftl').include />");
    t.assert_output_for_named("lib/test2.ftl", "included");

    t.add_template("lib/test3.ftl", "<@.getOptionalTemplate('inc.ftl').include />");
    t.assert_output_for_named("lib/test3.ftl", "included");

    t.add_template("sub/test4.ftl", "<@.getOptionalTemplate('../lib/inc.ftl').include />");
    t.assert_output_for_named("sub/test4.ftl", "included");
}

#[test]
fn test_use_case1() {
    let (mut t, _) = template_test();
    t.add_template("lib/inc.ftl", "included");
    t.assert_output(
        &[
            "<#macro test templateName>",
            "<#local t = .getOptionalTemplate(templateName)>",
            "<#if t.exists>",
            "before <@t.include /> after",
            "<#else>",
            "missing",
            "</#if>",
            "</#macro>",
            "<@test 'lib/inc.ftl' />; ",
            "<@test 'inc.ftl' />",
        ]
        .concat(),
        "before included after; missing",
    );
}

#[test]
fn test_use_case2() {
    let (mut t, _) = template_test();
    t.add_template("found.ftl", "found");
    t.assert_output(
        &[
            "<@(",
            ".getOptionalTemplate('missing1.ftl').include!",
            ".getOptionalTemplate('missing2.ftl').include!",
            ".getOptionalTemplate('found.ftl').include!",
            ".getOptionalTemplate('missing3.ftl').include",
            ") />",
        ]
        .concat(),
        "found",
    );
    t.assert_output(
        &[
            "<#macro fallback>fallback</#macro>",
            "<@(",
            ".getOptionalTemplate('missing1.ftl').include!",
            ".getOptionalTemplate('missing2.ftl').include!",
            "fallback",
            ") />",
        ]
        .concat(),
        "fallback",
    );
}

#[test]
fn test_wrong_arguments() {
    let (mut t, _) = template_test();
    t.assert_error_contains("<#assign t = .getOptionalTemplate()>", &[".getOptionalTemplate", "arguments", "none"]);
    t.assert_error_contains("<#assign t = .get_optional_template()>", &[".get_optional_template", "arguments", "none"]);
    t.assert_error_contains("<#assign t = .getOptionalTemplate(1, 2, 3)>", &["arguments", "3"]);
    t.assert_error_contains("<#assign t = .getOptionalTemplate(1)>", &["#1", "string", "number"]);
    t.assert_error_contains("<#assign t = .getOptionalTemplate('x', 1)>", &["#2", "hash", "number"]);
    t.assert_error_contains(
        "<#assign t = .getOptionalTemplate('x', { 'foo': 1 })>",
        &["#2", "foo", "encoding", "parse"],
    );
    t.assert_error_contains(
        "<#assign t = .getOptionalTemplate('x', { 'parse': 1 })>",
        &["#2", "parse", "number", "boolean"],
    );
    t.assert_error_contains(
        "<#assign t = .getOptionalTemplate('x', { 'encoding': 1 })>",
        &["#2", "encoding", "number", "string"],
    );

    t.add_template("inc.ftl", "Exists...");
    t.assert_error_contains("<@.getOptionalTemplate('inc.ftl').include x=1 />", &["no parameters"]);
    t.assert_error_contains("<@.getOptionalTemplate('inc.ftl').include>x</@>", &["no nested content"]);
    t.assert_error_contains("<@.getOptionalTemplate('inc.ftl').include; x />", &["no loop variables"]);
    t.assert_error_contains("<#assign x = .getOptionalTemplate('inc.ftl').import(1)>", &["no parameters"]);
}
