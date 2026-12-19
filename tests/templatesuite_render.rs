//! Upstream's template suite rendered (`TemplateTestSuite`/`TemplateTestCase`): every `testcases.xml` case in scope
//! for Keycloak (all but [`EXCLUDED`]) is processed at incompatible_improvements 2.3.0 (Keycloak's) under
//! TemplateTestCase's configuration (locale en_US, time zone GMT+1, the template loader removing the copyright comment,
//! no output format for `.ftl` at 2.3.0) with the case's own settings applied (`strict_syntax`, `locale`,
//! `classic_compatible`, `input_encoding`, ...), and its data model (the `assert`, `assertEquals`, `assertFails` and
//! `noOutput` directives, `message`, `testName`, and the per-case values, Java beans as fixtures), and must succeed
//! with the expected output, compared as upstream's `FileTestCase` does.
//!
//! `tests/templatesuite_render.txt` lists every case as `pass`, `fail <reason>`, or `exclude <reason>` (out of scope
//! for Keycloak, with an earlier change's reason; see `docs/upstream-tests.md`); the test checks both ways, so a
//! case that starts passing must be moved to `pass`, and prints the measured tally (pass, fail and excluded out of
//! the suite's total). `TEMPLATESUITE_WRITE=1 cargo test --test templatesuite_render` rewrites the list from the
//! current results (the reason is the first line of the failure).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::rc::Rc;

use common::suite_models;
use freemarker::beans::JavaValue;
use freemarker::engine::{Configuration, DirectiveCall, DirectiveModel, Flow, TemplateLoader};
use freemarker::lexer::jquote;
use freemarker::model::*;
use freemarker::number::Number;
use freemarker::parser::ParserConfig;

fn suite_dir() -> std::path::PathBuf {
    common::root().join("upstream/src/test/resources/freemarker/test/templatesuite")
}

/// `TestUtil.removeFTLCopyrightComment`.
fn remove_ftl_copyright_comment(ftl: &str) -> String {
    let Some(idx) = ftl.find("copyright").or_else(|| ftl.find("Copyright")) else { return ftl.to_string() };
    let before = &ftl[..idx];
    let ab = before.rfind("<#--");
    let sb = before.rfind("[#--");
    let square = sb.map(|x| x as i64).unwrap_or(-1) > ab.map(|x| x as i64).unwrap_or(-1);
    let first = if square { sb } else { ab }.expect("Can't find copyright comment start");
    let end_start =
        ftl[idx..].find(if square { "--]" } else { "-->" }).expect("Can't find copyright comment end") + idx;
    let last = end_start + 2;
    let b = ftl.as_bytes();
    let nl = if last + 1 < b.len() && (b[last + 1] == b'\n' || b[last + 1] == b'\r') {
        if b[last + 1] == b'\r' && last + 2 < b.len() && b[last + 2] == b'\n' { 2 } else { 1 }
    } else {
        0
    };
    format!("{}{}", &ftl[..first], &ftl[last + nl + 1..])
}

/// `CopyrightCommentRemoverTemplateLoader` over `FileTemplateLoader(templates)`, read as UTF-8.
struct SuiteLoader;

impl TemplateLoader for SuiteLoader {
    fn load(&self, name: &str) -> Option<String> {
        let p = suite_dir().join("templates").join(name);
        if !p.is_file() {
            return None;
        }
        let s = common::read_template(&p);
        Some(remove_ftl_copyright_comment(&s))
    }
    /// The file read in `encoding`, then the comment removed (`CopyrightCommentRemoverTemplateLoader.getReader`).
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        let p = suite_dir().join("templates").join(name);
        if !p.is_file() {
            return None;
        }
        let bytes = fs::read(&p).unwrap();
        Some(
            freemarker::engine::url::java_new_string(&bytes, encoding)
                .map(|s| remove_ftl_copyright_comment(&s))
                .ok_or_else(|| encoding.to_string()),
        )
    }
}

fn param<'a>(call: &'a DirectiveCall<'_, '_>, name: &str) -> Option<&'a Option<Model>> {
    call.params.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

fn assertion_failed(call: &mut DirectiveCall<'_, '_>, msg: &str) -> Flow {
    call.error_with_class("freemarker.test.utility.AssertationFailedInTemplateException", msg)
}

struct AssertDirective;
impl TemplateModel for AssertDirective {
    fn class_name(&self) -> &str {
        "freemarker.test.utility.AssertDirective"
    }
    fn as_directive(&self) -> Option<&dyn DirectiveModel> {
        Some(self)
    }
}
impl DirectiveModel for AssertDirective {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        let test = param(call, "test").cloned().flatten();
        let Some(test) = test else { return Err(call.error("Missing required parameter \"test\".")) };
        match test.as_boolean() {
            None => Err(assertion_failed(
                call,
                &format!(
                    "Assertion failed:\nThe value had to be boolean, but it was of type{}",
                    ftl_type_description(Some(test.as_ref()))
                ),
            )),
            Some(b) if !b.get_as_boolean().unwrap() => {
                Err(assertion_failed(call, "Assertion failed:\nthe value was false."))
            }
            _ => Ok(()),
        }
    }
}

fn unwrap_for_message(m: Option<&Model>) -> String {
    match m {
        None => "null".into(),
        Some(m) => {
            if let Some(n) = m.as_number() {
                n.get_as_number().unwrap().to_java_string()
            } else if let Some(s) = m.as_scalar() {
                jquote(&s.get_as_string().unwrap().unwrap_or_default())
            } else if let Some(b) = m.as_boolean() {
                b.get_as_boolean().unwrap().to_string()
            } else {
                m.class_name().to_string()
            }
        }
    }
}

struct AssertEqualsDirective;
impl TemplateModel for AssertEqualsDirective {
    fn class_name(&self) -> &str {
        "freemarker.test.utility.AssertEqualsDirective"
    }
    fn as_directive(&self) -> Option<&dyn DirectiveModel> {
        Some(self)
    }
}
impl DirectiveModel for AssertEqualsDirective {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        let actual = param(call, "actual").cloned().flatten();
        let expected = param(call, "expected").cloned().flatten();
        let (Some(a), Some(e)) = (actual.clone(), expected.clone()) else {
            return Err(call.error("Missing required parameter."));
        };
        if !call.env.apply_equals_operator_lenient(&a, &e)? {
            let msg = format!(
                "Assertion failed:\nExpected: {}\nActual: {}",
                unwrap_for_message(expected.as_ref()),
                unwrap_for_message(actual.as_ref())
            );
            return Err(assertion_failed(call, &msg));
        }
        Ok(())
    }
}

struct AssertFailsDirective;
impl TemplateModel for AssertFailsDirective {
    fn class_name(&self) -> &str {
        "freemarker.test.utility.AssertFailsDirective"
    }
    fn as_directive(&self) -> Option<&dyn DirectiveModel> {
        Some(self)
    }
}
impl DirectiveModel for AssertFailsDirective {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        let s = |v: Option<&Option<Model>>| {
            v.cloned().flatten().and_then(|m| m.as_scalar().map(|s| s.get_as_string().unwrap().unwrap_or_default()))
        };
        let message = s(param(call, "message"));
        let exception = s(param(call, "exception"));
        // `Pattern.compile(messageRegexp, Pattern.CASE_INSENSITIVE)`, java.util.regex as java-compat-rs ports it.
        let regexp = s(param(call, "messageRegexp")).map(|r| {
            freemarker::engine::regex::Pattern::compile(&r, freemarker::engine::regex::CASE_INSENSITIVE).unwrap()
        });
        if param(call, "causeNestingLevel").is_some() {
            return Err(call.error("assertFails: causeNestingLevel is not ported."));
        }
        if !call.has_body() {
            return Ok(());
        }
        match call.render_body_to_string() {
            Ok(_) => Err(assertion_failed(call, "Block was expected to fail, but it didn't.")),
            Err(Flow::Error(e)) => {
                if let Some(m) = &message {
                    if !e.description.to_lowercase().contains(&m.to_lowercase()) {
                        let msg = format!(
                            "Failure is not like expected. The exception message:\n{}\ndoesn't contain:\n{}.",
                            jquote(&e.description),
                            jquote(m)
                        );
                        return Err(assertion_failed(call, &msg));
                    }
                }
                if let Some(r) = &regexp {
                    if r.find_at(&e.message, 0).unwrap().is_none() {
                        let msg = format!(
                            "Failure is not like expected. The exception message:\n{}\ndoesn't match this regexp:\n{}.",
                            jquote(&e.message),
                            jquote(r.pattern())
                        );
                        return Err(assertion_failed(call, &msg));
                    }
                }
                if let Some(x) = &exception {
                    if !e.class.contains(x.as_str()) {
                        let msg = format!(
                            "Failure is not like expected. The exception class name {} doesn't contain.",
                            jquote(&e.class)
                        );
                        return Err(assertion_failed(call, &msg));
                    }
                }
                Ok(())
            }
            Err(other) => Err(other),
        }
    }
}

struct NoOutputDirective;
impl TemplateModel for NoOutputDirective {
    fn class_name(&self) -> &str {
        "freemarker.test.utility.NoOutputDirective"
    }
    fn as_directive(&self) -> Option<&dyn DirectiveModel> {
        Some(self)
    }
}
impl DirectiveModel for NoOutputDirective {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        call.render_body_to_string().map(|_| ())
    }
}

/// A `TemplateCollectionModel` that is not a sequence.
struct Collection(Vec<Option<Model>>, &'static str);
impl TemplateModel for Collection {
    fn class_name(&self) -> &str {
        self.1
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}
impl CollectionModel for Collection {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(self.0.clone())
    }
}

/// `BooleanHash1`.
struct BooleanHash1;
impl TemplateModel for BooleanHash1 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.BooleanHash1"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl HashModel for BooleanHash1 {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(Some(match key {
            "temp" => SimpleScalar::model("Hello, world."),
            "boolean" => BooleanValue::model(false),
            _ => SimpleScalar::model("Just another key..."),
        }))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(true)
    }
}

/// `BooleanHash2`.
struct BooleanHash2;
impl TemplateModel for BooleanHash2 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.BooleanHash2"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl HashModel for BooleanHash2 {
    fn get(&self, _: &str) -> ModelResult<Option<Model>> {
        Ok(None)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

/// `JavaObjectInfo.INSTANCE` as `DefaultObjectWrapper` wraps it: `info(o)` is the class name and the quoted
/// `toString()` of the Java object behind a model.
struct JavaObjectInfo;
impl TemplateModel for JavaObjectInfo {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.StringModel"
    }
    fn wrapped_class_name(&self) -> Option<&str> {
        Some("freemarker.test.templatesuite.models.JavaObjectInfo")
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl HashModel for JavaObjectInfo {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(if key == "info" { Some(Rc::new(JavaObjectInfoMethod)) } else { None })
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}
struct JavaObjectInfoMethod;
impl TemplateModel for JavaObjectInfoMethod {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.SimpleMethodModel"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl MethodModel for JavaObjectInfoMethod {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let Some(Some(m)) = args.first() else { return Ok(Some(SimpleScalar::model("null"))) };
        let (class, text) = if let Some(n) = m.as_number() {
            let n = n.get_as_number()?;
            (n.class_name().to_string(), n.to_java_string())
        } else if let Some(s) = m.as_scalar() {
            (m.wrapped_class_name().unwrap_or("java.lang.String").to_string(), s.get_as_string()?.unwrap_or_default())
        } else {
            panic!("javaObjectInfo.info of a {} is not modelled", m.class_name());
        };
        Ok(Some(SimpleScalar::model(format!("{class} {}", jquote(&text)))))
    }
}

/// A `java.util.TimeZone` as `DefaultObjectWrapper` wraps it (a `StringModel`, an `AdapterTemplateModel`).
struct TimeZoneBean(java_compat::util::TimeZone);
impl TemplateModel for TimeZoneBean {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.StringModel"
    }
    fn wrapped_class_name(&self) -> Option<&str> {
        Some("sun.util.calendar.ZoneInfo")
    }
    fn adapted_time_zone(&self) -> Option<java_compat::util::TimeZone> {
        Some(self.0.clone())
    }
}

/// An object whose `toString()` is "GMT+02", wrapped by `DefaultObjectWrapper` (a `StringModel`: a scalar whose
/// adapted object is no `TimeZone`).
struct ToStringBean(&'static str);
impl TemplateModel for ToStringBean {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.StringModel"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl ScalarModel for ToStringBean {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(self.0.to_string()))
    }
}

/// `TemplateTestCase.TestBoolean`: a boolean (true) that is also a string ("de").
struct TestBoolean;
impl TemplateModel for TestBoolean {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.TemplateTestCase$TestBoolean"
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl BooleanModel for TestBoolean {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(true)
    }
}
impl ScalarModel for TestBoolean {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("de".into()))
    }
}

struct Case {
    name: String,
    template: String,
    expected: String,
    no_output: bool,
    settings: BTreeMap<String, String>,
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    Some(tag[start..start + tag[start..].find('"')?].to_string())
}

fn cases() -> Vec<Case> {
    let xml = fs::read_to_string(suite_dir().join("testcases.xml")).unwrap();
    let body = &xml[xml.find("<testCases>").unwrap()..];
    let mut out = Vec::new();
    for chunk in body.split("<testCase ").skip(1) {
        let tag_end = chunk.find('>').unwrap();
        let tag = format!(" {}", &chunk[..tag_end]);
        let name = attr(&tag, "name").unwrap();
        let base = name.split("[#endTN]").next().unwrap().to_string();
        let mut settings = BTreeMap::new();
        if !tag.trim_end().ends_with('/') {
            let inner = &chunk[tag_end..chunk.find("</testCase>").unwrap_or(chunk.len())];
            if let Some(i) = inner.find("<setting") {
                let s = &inner[i..];
                let s = &s[..s.find("/>").unwrap()];
                for key in [
                    "auto_import",
                    "classic_compatible",
                    "clear_encoding_map",
                    "input_encoding",
                    "locale",
                    "object_wrapper",
                    "output_encoding",
                    "output_dir",
                    "strict_syntax",
                    "new_builtin_class_resolver",
                    "url_escaping_charset",
                    "incompatible_improvements",
                    "time_zone",
                    "api_builtin_enabled",
                ] {
                    if let Some(v) = attr(&format!(" {s}"), key) {
                        settings.insert(key.to_string(), v);
                    }
                }
            }
        }
        out.push(Case {
            template: attr(&tag, "template").unwrap_or_else(|| format!("{base}.ftl")),
            expected: attr(&tag, "expected").unwrap_or_else(|| format!("{}.txt", name.replace("[#endTN]", ""))),
            no_output: attr(&tag, "noOutput").as_deref() == Some("true"),
            name,
            settings,
        });
    }
    out
}

/// The cases out of scope for this port, with the reason: an earlier change's verdicts
/// (`docs/upstream-tests.md`; paths without a directory are under upstream's `src/main/java/freemarker/` or the
/// suite's `TemplateTestCase.java`). Every other case runs under its configuration; an excluded case is listed as
/// `exclude <reason>` and counted apart from failures.
const EXCLUDED: &[(&str, &str)] = &[
    (
        "api-builtins",
        "api_builtin_enabled=true: Keycloak leaves it false (Configurable.java:485) and #setting cannot set \
         it (PropertySetting.java:43-67); also a DOW 2.3.22 wrapper",
    ),
    (
        "api-builtins[#endTN]-bw",
        "api_builtin_enabled=true with BeansWrapper(2.3.0): neither reachable (Configurable.java:485, \
         PropertySetting.java:43-67)",
    ),
    (
        "bean-maps",
        "its data model is built by seven Java7MembersOnlyBeansWrappers with non-default exposure levels and \
         simpleMapWrapper (TemplateTestCase.java:210-247); Keycloak's DefaultObjectWrapper 2.3.0 copies every \
         Map into a SimpleHash (DefaultObjectWrapper.java:235-238)",
    ),
    (
        "beans",
        "plain BeansWrapper with static/enum models and a ResourceBundleModel \
         (TemplateTestCase.java:249-262); Keycloak wraps with DefaultObjectWrapper 2.3.0, which copies Maps \
         into SimpleHash (DefaultObjectWrapper.java:235-238) and exposes no statics",
    ),
    (
        "dateformat-java",
        "the real 2.3.32 on Keycloak's JDK 21 differs from upstream's Java 8 expected output: CLDR 42's en_US \
         time patterns put U+202F before AM/PM where expected/dateformat-java.txt has a space; its styles are \
         render vectors (tests/render/dates.json styles-*), its hu_HU line too (tests/render/locales.json \
         dateformat-java-hu)",
    ),
    (
        "dateformat-iso-bi-ici-2.3.21",
        "incompatible_improvements 2.3.21, max only; Keycloak runs 2.3.0 (Configuration.java:486); \
         dateformat-iso-bi covers 2.3.0",
    ),
    (
        "default-xmlns",
        "XML: a DOM NodeModel (TemplateTestCase.java:325-328); Keycloak never puts a DOM node in a data model \
         and a template cannot make one",
    ),
    ("encoding-builtins[#endTN]-ici-2.3.20", "ici 2.3.20, max only; encoding-builtins covers 2.3.0"),
    (
        "list[#endTN]-collectionAdapter",
        "DefaultObjectWrapper 2.3.22 container adapters; Keycloak's 2.3.0 wrapper copies \
         (DefaultObjectWrapper.java:222-238); the base case list runs",
    ),
    ("list2[#endTN]-collectionAdapter", "DOW 2.3.22 adapters (as above); list2 runs"),
    ("list3[#endTN]-collectionAdapter", "DOW 2.3.22 adapters (as above); list3 runs"),
    ("list-bis[#endTN]-collectionAdapter", "DOW 2.3.22 adapters (as above); list-bis runs"),
    ("listhashliteral[#endTN]-ici-2.3.21", "ici 2.3.21, max only; the -ici-2.3.20 variant covers 2.3.0"),
    (
        "number-format",
        "the real 2.3.32 on Keycloak's JDK 21 differs from upstream's Java 8 expected output: CLDR's fr_FR \
         groups with U+202F where expected/number-format.txt has U+00A0, and the c format's NaN is \"NaN\" \
         where the 2.3.0 branch asserts U+FFFD; the template, its assertions printing both sides, is a render \
         vector (tests/render/locales.json upstream-number-format)",
    ),
    ("range-ici-2.3.21", "ici 2.3.21, max only; range-ici-2.3.20 covers 2.3.0"),
    ("range-lazy", "ici 2.3.22 only (lazy evaluation)"),
    (
        "sequence-builtins[#endTN]-with-BeansWrapper",
        "plain BeansWrapper; the DefaultObjectWrapper variant (Keycloak's) runs",
    ),
    (
        "sequence-builtins[#endTN]-with-DefaultObjectWrapper-collAdapters",
        "DOW 2.3.22 adapters; the DefaultObjectWrapper variant runs",
    ),
    (
        "sequence-builtins[#endTN]-with-SimpleObjectWrapper",
        "SimpleObjectWrapper; the DefaultObjectWrapper variant runs",
    ),
    (
        "transforms",
        "its expected output includes Jython output (JythonRuntime?new, transforms.ftl:104); the HtmlEscape, \
         StandardCompress and TransformHashWrapper parts are render vectors (tests/render/dynamic.json)",
    ),
    ("type-builtins[#endTN]-ici-2.3.21", "ici 2.3.21, 2.3.23 only; type-builtins covers 2.3.0"),
    ("type-builtins[#endTN]-ici-2.3.24", "ici 2.3.24, max only"),
    ("xml-fragment", "XML: a DOM NodeModel (TemplateTestCase.java:354-360), unreachable from Keycloak"),
    ("xmlns1", "XML: a DOM NodeModel (TemplateTestCase.java:361-364), unreachable from Keycloak"),
    (
        "xmlns2",
        "XML, a DOM NodeModel (TemplateTestCase.java:365-368), unreachable from Keycloak; it runs at the \
         default wrapper but still needs W3C DOM and XPath",
    ),
    ("xmlns3", "XML: a DOM NodeModel (TemplateTestCase.java:369-372), unreachable from Keycloak"),
    ("xmlns4", "XML: a DOM NodeModel (TemplateTestCase.java:369-372), unreachable from Keycloak"),
    ("xmlns5", "XML: a DOM NodeModel (TemplateTestCase.java:373-376), unreachable from Keycloak"),
    ("xml-ns_prefix-scope", "XML, a DOM NodeModel (TemplateTestCase.java:377-380), unreachable from Keycloak"),
    (
        "new-defaultresolver",
        "its output comes from ObjectConstructor building java.lang.String (new-defaultresolver.ftl:21), an \
         arbitrary JVM class",
    ),
    (
        "new-unrestricted",
        "ObjectConstructor?new instantiates an arbitrary Java class (ObjectConstructor.java:41-50); no JVM in \
         a Rust engine",
    ),
    (
        "new-safer",
        "new_builtin_class_resolver=safer: Keycloak keeps UNRESTRICTED (Configurable.java:477) and templates \
         cannot set it",
    ),
    ("new-allowsnothing", "new_builtin_class_resolver=allows_nothing, unreachable as new-safer"),
    ("new-optin", "opt-in class resolver with trusted templates, unreachable as new-safer"),
    ("string-builtins-ici-2.3.20", "ici 2.3.20 only (template language 2.3.20, Template.java:345-354)"),
    (
        "string-builtins-ici-2.3.19",
        "ici 2.3.19 only: 2.3.19 is its own template language version, not 2.3.0 (Template.java:348-353)",
    ),
    (
        "overloaded-methods-2-inc-bwici-2.3.20",
        "plain BeansWrapper (2.3.20, sorted methods): the template's dow=false branches \
         (overloaded-methods-2-common.ftl:21) are unreachable; the -dow variants cover Keycloak's wrapper",
    ),
    ("overloaded-methods-2-desc-bwici-2.3.20", "plain BeansWrapper, as the -inc- case"),
    (
        "overloaded-methods-2-bwici-2.3.21[#endTN]-inc",
        "BeansWrapper at 2.3.21: post-2.3.21 overload resolution (BeansWrapper.java:888-895); Keycloak \
         resolves in 2.3.0 mode",
    ),
    ("overloaded-methods-2-bwici-2.3.21[#endTN]-desc", "as -inc (2.3.21 overload resolution)"),
    (
        "overloaded-methods-2-bwici-2.3.21[#endTN]-inc-dow",
        "DOW at 2.3.21 overload resolution (BeansWrapper.java:888-895)",
    ),
    ("overloaded-methods-2-bwici-2.3.21[#endTN]-desc-dow", "DOW at 2.3.21 overload resolution"),
    ("overloaded-methods-2-bwici-2.3.21[#endTN]-inc-dow-2.3.22", "DOW at 2.3.22 (adapters + 2.3.21 overloads)"),
    ("overloaded-methods-2-bwici-2.3.21[#endTN]-desc-dow-2.3.22", "DOW at 2.3.22 (adapters + 2.3.21 overloads)"),
];

/// Whether the case runs at incompatible_improvements 2.3.0 (`min` or `2.3.0` in its list; the default is
/// `min, max`).
fn runs_at_2_3_0(c: &Case) -> bool {
    match c.settings.get("incompatible_improvements") {
        None => true,
        Some(l) => l.split(',').map(str::trim).any(|v| v == "min" || v == "2.3.0"),
    }
}

/// A setting of an in-scope case that this harness does not apply (a harness gap, not a reason to skip the case).
fn unsupported_setting(c: &Case) -> Option<String> {
    for (k, v) in &c.settings {
        match k.as_str() {
            "incompatible_improvements" | "auto_import" => {}
            // Keycloak's: `new Configuration()`'s object wrapper is a DefaultObjectWrapper at 2.3.0. A
            // DefaultObjectWrapper at 2.3.20 behaves as at 2.3.0 (DefaultObjectWrapper.java:450-455,
            // BeansWrapper.java:888-895); the `*Inc*`/`*Desc*` subclasses only sort the introspected methods, which a
            // fixture fixes by construction.
            "object_wrapper"
                if v == "freemarker.template.DefaultObjectWrapper"
                    || v == "freemarker.ext.beans.DefaultObjectWrapperInc2003020"
                    || v == "freemarker.ext.beans.DefaultObjectWrapperDesc2003020" => {}
            "locale"
            | "output_encoding"
            | "url_escaping_charset"
            | "strict_syntax"
            | "input_encoding"
            | "classic_compatible" => {}
            // `Configuration.clearEncodingMap()`: the template is then read in `input_encoding`. This port has no
            // locale-to-charset map (Keycloak passes the encoding explicitly), so clearing it changes nothing.
            "clear_encoding_map" => {}
            _ => return Some(format!("{k}={v}")),
        }
    }
    None
}

fn data_model(c: &Case) -> (Model, Vec<(String, Model)>) {
    let simple = c.name.split("[#endTN]").next().unwrap();
    let h = SimpleHash::new();
    h.put("assert", Rc::new(AssertDirective));
    h.put("assertEquals", Rc::new(AssertEqualsDirective));
    h.put("assertFails", Rc::new(AssertFailsDirective));
    h.put("noOutput", Rc::new(NoOutputDirective));
    h.put("testName", SimpleScalar::model(simple));
    h.put("iciIntValue", SimpleNumber::model(2_003_000));
    h.put("message", SimpleScalar::model("Hello, world!"));
    h.put("javaObjectInfo", Rc::new(JavaObjectInfo));
    let mut shared = Vec::new();
    match simple {
        "boolean" => {
            for (k, b) in
                [("boolean1", false), ("boolean2", true), ("boolean3", true), ("boolean4", true), ("boolean5", false)]
            {
                h.put(k, BooleanValue::model(b));
            }
            let l1 = vec![
                Some(SimpleScalar::model("false")),
                Some(SimpleScalar::model("0")),
                Some(BooleanValue::model(false)),
                Some(BooleanValue::model(true)),
                Some(BooleanValue::model(true)),
                Some(BooleanValue::model(true)),
                Some(BooleanValue::model(false)),
            ];
            h.put("list1", SimpleSequence::with_class(l1, "freemarker.test.templatesuite.models.BooleanList1"));
            h.put("list2", SimpleSequence::with_class(Vec::new(), "freemarker.test.templatesuite.models.BooleanList2"));
            h.put("hash1", Rc::new(BooleanHash1));
            h.put("hash2", Rc::new(BooleanHash2));
        }
        s if s.starts_with("sequence-builtins") => {
            let abc =
                || vec![Some(SimpleScalar::model("a")), Some(SimpleScalar::model("b")), Some(SimpleScalar::model("c"))];
            // DefaultObjectWrapper(2.3.0) copies a Set into a SimpleSequence (TreeSet order; the HashSet of "a", "b",
            // "c" iterates in that order too).
            h.put("abcSet", SimpleSequence::model(abc()));
            h.put("abcSetNonSeq", Rc::new(Collection(abc(), "freemarker.template.DefaultNonListCollectionAdapter")));
            // TemplateTestCase adds the three nulls meant for listWithNullsOnly to listWithNull.
            h.put(
                "listWithNull",
                SimpleSequence::model(vec![
                    Some(SimpleScalar::model("a")),
                    None,
                    Some(SimpleScalar::model("c")),
                    None,
                    None,
                    None,
                ]),
            );
            h.put("listWithNullsOnly", SimpleSequence::model(Vec::new()));
            h.put("abcCollection", Rc::new(Collection(abc(), "freemarker.template.SimpleCollection")));
            h.put("set", SimpleSequence::model(abc()));
        }
        s if s.starts_with("dateformat") => {
            // new GregorianCalendar(2002, 10, 15, 14, 54, 13) with its time zone then set to GMT.
            let millis = 1_037_372_053_000;
            h.put("date", Rc::new(SimpleDate { millis, date_type: DateType::DateTime, class: DateClass::UtilDate }));
            h.put("unknownDate", SimpleDate::model(millis, DateType::Unknown));
            h.put("javaGMT02", Rc::new(TimeZoneBean(java_compat::util::TimeZone::get("GMT+02"))));
            h.put("javaUTC", Rc::new(TimeZoneBean(java_compat::util::TimeZone::get("UTC"))));
            h.put("adaptedToStringScalar", Rc::new(ToStringBean("GMT+02")));
            h.put("sqlDate", SimpleDate::wrap(1_273_955_885_023, DateClass::SqlDate));
            h.put("sqlTime", SimpleDate::wrap(74_285_023, DateClass::SqlTime));
        }
        "stringbimethods" => h.put("multi", Rc::new(TestBoolean)),
        _ if ["list.ftl", "list2.ftl", "list3.ftl"].contains(&c.template.as_str()) || simple == "listhash" => {
            h.put("listables", suite_models::listables());
        }
        "simplehash-char-key" => {
            let s = suite_models::java_string;
            let c = || JavaValue::Char(u16::from(b'c'));
            h.put("mStringC", suite_models::hash_map(vec![(s("c"), s("string"))]));
            h.put("mStringCNull", suite_models::hash_map(vec![(s("c"), JavaValue::Null)]));
            h.put("mCharC", suite_models::hash_map(vec![(c(), s("char"))]));
            h.put("mCharCNull", suite_models::hash_map(vec![(s("c"), JavaValue::Null)]));
            h.put(
                "mMixed",
                suite_models::hash_map(vec![
                    (c(), s("char")),
                    (s("s"), s("string")),
                    (s("s2"), s("string2")),
                    (s("s2n"), JavaValue::Null),
                ]),
            );
        }
        "multimodels" => {
            h.put("test", SimpleScalar::model("selftest"));
            h.put("self", SimpleScalar::model("self"));
            h.put("zero", SimpleNumber::model(Number::Int(0)));
            h.put("data", Rc::new(suite_models::MultiModel1::new()));
        }
        s if s.starts_with("type-builtins") => {
            h.put("testmethod", Rc::new(suite_models::TestMethod));
            h.put("testnode", Rc::new(suite_models::TestNode));
            h.put("testcollection", Rc::new(Collection(Vec::new(), "freemarker.template.SimpleCollection")));
            h.put("testcollectionEx", Rc::new(suite_models::EmptyCollectionEx));
            h.put("bean", suite_models::test_bean());
        }
        "varargs" => h.put("m", suite_models::var_arg_test_model()),
        s if s.starts_with("classic-compatible") => {
            // DefaultObjectWrapper(2.3.0) copies the array into a sequence; the BeansWrapper(2.3.0) values are
            // BeanModels.
            let abc = vec!["a", "b", "c"];
            h.put("array", SimpleSequence::model(abc.iter().map(|s| Some(SimpleScalar::model(*s))).collect()));
            h.put("beansArray", Rc::new(suite_models::BeansArray(abc)));
            h.put("beanTrue", suite_models::BeansBoolean::model(true));
            h.put("beanFalse", suite_models::BeansBoolean::model(false));
        }
        s if s.starts_with("boolean-formatting") => {
            h.put("beansBoolean", suite_models::BeansBoolean::model(true));
            h.put("booleanAndString", Rc::new(suite_models::BooleanAndString));
            h.put("booleanVsStringMethods", suite_models::boolean_vs_string_methods());
        }
        s if s.starts_with("overloaded-methods-") && !s.starts_with("overloaded-methods-2-") => {
            h.put("obj", suite_models::overloaded_methods());
        }
        s if s.starts_with("overloaded-methods-2-") => {
            // TemplateTestCase.java:447-453. Only the DefaultObjectWrapper*2003020 cases are in scope: dow, and
            // dowPre22 as its incompatible_improvements (2.3.20) is below 2.3.22.
            let wrapper = c.settings.get("object_wrapper").map(String::as_str).unwrap_or_default();
            let desc = wrapper.contains("Desc");
            h.put("obj", common::overloaded_methods_2::overloaded_methods_2(desc));
            let dow = wrapper.starts_with("freemarker.ext.beans.DefaultObjectWrapper");
            h.put("dow", BooleanValue::model(dow));
            h.put("dowPre22", BooleanValue::model(dow));
        }
        "date-type-builtins" => {
            // new GregorianCalendar(2003, 4 - 1, 5, 6, 7, 8) in UTC, as a java.util.Date and the three java.sql types.
            let millis = 1_049_522_828_000;
            h.put("unknown", SimpleDate::wrap(millis, DateClass::UtilDate));
            h.put("timeOnly", SimpleDate::wrap(millis, DateClass::SqlTime));
            h.put("dateOnly", SimpleDate::wrap(millis, DateClass::SqlDate));
            h.put("dateTime", SimpleDate::wrap(millis, DateClass::SqlTimestamp));
        }
        "number-format" => {
            // TemplateTestCase: SimpleNumbers of Integer, Double and BigDecimal values.
            let bd = |unscaled: i64, scale: i32| {
                SimpleNumber::model(Number::BigDecimal(freemarker::number::BigDecimal::new(unscaled.into(), scale)))
            };
            h.put("int", SimpleNumber::model(Number::Int(1)));
            h.put("double", SimpleNumber::model(Number::Double(1.0)));
            h.put("double2", SimpleNumber::model(Number::Double(1.0 + 1e-15)));
            h.put("double3", SimpleNumber::model(Number::Double(1e-16)));
            h.put("double4", SimpleNumber::model(Number::Double(-1e-16)));
            h.put("bigDecimal", bd(1, 0));
            h.put("bigDecimal2", bd(1, 16));
        }
        "number-to-date" => {
            h.put("bigInteger", SimpleNumber::model(Number::BigInteger(1_305_575_275_540i64.into())));
            h.put(
                "bigDecimal",
                SimpleNumber::model(Number::BigDecimal(
                    freemarker::number::BigDecimal::parse("1305575275539.5").unwrap(),
                )),
            );
        }
        "var-layers" => {
            h.put("x", SimpleNumber::model(4));
            h.put("z", SimpleNumber::model(4));
            shared.push(("y".to_string(), SimpleNumber::model(7)));
        }
        "number-math-builtins" => {
            for (k, n) in [
                ("fNan", Number::Float(f32::NAN)),
                ("dNan", Number::Double(f64::NAN)),
                ("fNinf", Number::Float(f32::NEG_INFINITY)),
                ("dPinf", Number::Double(f64::INFINITY)),
                ("fn", Number::Float(-0.05)),
                ("dn", Number::Double(-0.05)),
                ("ineg", Number::Int(-5)),
                ("ln", Number::Long(-5)),
                ("sn", Number::Short(-5)),
                ("bn", Number::Byte(-5)),
                ("bin", Number::BigInteger(5.into())),
                ("bdn", Number::BigDecimal(freemarker::number::BigDecimal::parse("-0.05").unwrap())),
                ("fp", Number::Float(0.05)),
                ("dp", Number::Double(0.05)),
                ("ip", Number::Int(5)),
                ("lp", Number::Long(5)),
                ("sp", Number::Short(5)),
                ("bp", Number::Byte(5)),
                ("bip", Number::BigInteger(5.into())),
                ("bdp", Number::BigDecimal(freemarker::number::BigDecimal::parse("0.05").unwrap())),
            ] {
                h.put(k, SimpleNumber::model(n));
            }
        }
        _ => {}
    }
    (Rc::new(h), shared)
}

fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// `StringUtil.getYesNo`.
fn yes_no(v: &str) -> bool {
    let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
    match v.to_ascii_lowercase().as_str() {
        "y" | "yes" | "t" | "true" => true,
        "n" | "no" | "f" | "false" => false,
        _ => panic!("Illegal boolean value: {v}"),
    }
}

/// Runs a case: `Ok(())` if it passes, else why not.
fn run(c: &Case) -> Result<(), String> {
    let mut cfg = Configuration::keycloak(Box::new(SuiteLoader));
    // The test models templates instantiate with ?new (TransformHashWrapper, NewTestModel).
    common::test_models::register(&mut cfg);
    common::suite_models::register(&mut cfg);
    // `strict_syntax` (StringUtil.getYesNo), the parser's default until a `#ftl strict_syntax` overrides it.
    let strict_syntax = c.settings.get("strict_syntax").is_none_or(|v| yes_no(v));
    cfg.parser_config = Box::new(move |_name: &str| ParserConfig { strict_syntax, ..ParserConfig::default() });
    // TemplateTestCase: conf.setDefaultEncoding(UTF-8), then the case's `input_encoding`.
    if let Some(v) = c.settings.get("input_encoding") {
        cfg.encoding = v.clone();
    }
    // TemplateTestCase: conf.setTimeZone(TimeZone.getTimeZone("GMT+1")).
    cfg.time_zone = java_compat::util::TimeZone::get("GMT+1");
    // testcases.xml's global <setting input_encoding="UTF-8" output_encoding="UTF-8" />, then the case's own.
    cfg.output_encoding = Some("UTF-8".into());
    if let Some(v) = c.settings.get("output_encoding") {
        cfg.output_encoding = Some(v.clone());
    }
    if let Some(v) = c.settings.get("url_escaping_charset") {
        cfg.url_escaping_charset = Some(v.clone());
    }
    // `Configurable.setSetting("classic_compatible", ...)`: an integer, else a yes/no value.
    if let Some(v) = c.settings.get("classic_compatible") {
        cfg.classic_compatible = v.parse().unwrap_or_else(|_| u8::from(yes_no(v)));
    }
    if let Some(v) = c.settings.get("locale") {
        cfg.locale = freemarker::engine::numfmt::deduce_locale(v);
    }
    let (model, shared) = data_model(c);
    for (k, v) in shared {
        cfg.shared.insert(k, v);
    }
    if let Some(ai) = c.settings.get("auto_import") {
        let parts: Vec<&str> = ai.split_whitespace().collect();
        cfg.auto_imports.push((parts[2].to_string(), parts[0].to_string()));
    }
    let out = cfg.process(&c.template, model).map_err(|e| format!("{}: {}", e.class, e.message))?;
    if c.no_output {
        return Ok(());
    }
    let path = suite_dir().join("expected").join(&c.expected);
    let expected = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // FileTestCase reads the expected file in getDefaultCharset(): the output encoding, else UTF-8.
    let expected = match cfg.output_encoding.as_deref().map(str::to_ascii_uppercase).as_deref() {
        Some("UTF-16") => {
            let units: Vec<u16> = expected.chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
            let units = units.strip_prefix(&[0xFEFF]).unwrap_or(&units);
            String::from_utf16_lossy(units)
        }
        Some("ISO-8859-1") => expected.iter().map(|&b| b as char).collect(),
        _ => String::from_utf8_lossy(&expected).into_owned(),
    };
    let mut expected = normalize(&common::remove_txt_copyright_comment(&expected));
    let actual = normalize(&out);
    if actual.ends_with('\n') && !expected.ends_with('\n') {
        expected.push('\n');
    } else if !actual.ends_with('\n') && expected.ends_with('\n') {
        expected.pop();
    }
    if expected == actual {
        Ok(())
    } else {
        Err(format!("output differs:\n--- expected\n{expected}\n--- actual\n{actual}"))
    }
}

#[test]
fn templatesuite_renders_as_freemarker_does() {
    let listed = fs::read_to_string(common::root().join("tests/templatesuite_render.txt")).unwrap();
    let mut status: BTreeMap<String, &str> = BTreeMap::new();
    for line in listed.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let (name, rest) = line.split_once(' ').unwrap();
        status.insert(name.to_string(), rest.split(' ').next().unwrap());
    }
    let mut problems = Vec::new();
    let mut eligible = 0;
    // The measured state, counted from this run (not from the list): every testcases.xml case is `pass`, `fail` or
    // `skip`, so the CI log states how much of FreeMarker's suite runs, whatever the list says.
    let (mut total, mut passed, mut failed, mut excluded) = (0, 0, 0, 0);
    let write = std::env::var("TEMPLATESUITE_WRITE").is_ok();
    let mut written = String::from(
        "# Upstream template-suite cases run at incompatible_improvements 2.3.0 (tests/templatesuite_render.rs):\n\
         # pass, fail, or exclude (out of scope for Keycloak, with the reason; docs/upstream-tests.md).\n",
    );
    let only = std::env::var("TEMPLATESUITE_CASE").ok();
    for c in cases() {
        total += 1;
        if let Some((_, why)) = EXCLUDED.iter().find(|(n, _)| *n == c.name) {
            excluded += 1;
            if write {
                written.push_str(&format!("{} exclude {why}\n", c.name));
            } else if status.get(&c.name) != Some(&"exclude") {
                problems.push(format!("{} is out of scope ({why}); list it as `exclude`", c.name));
            }
            continue;
        }
        // An in-scope case runs at 2.3.0 under its own settings; anything else is a harness gap to fix.
        if !runs_at_2_3_0(&c) {
            problems.push(format!("{} does not run at incompatible_improvements 2.3.0; exclude it", c.name));
            continue;
        }
        if let Some(s) = unsupported_setting(&c) {
            problems.push(format!("{}: the harness does not apply its setting {s}", c.name));
            continue;
        }
        eligible += 1;
        if only.as_deref().is_some_and(|o| o != c.name) {
            continue;
        }
        let r = run(&c);
        if r.is_ok() {
            passed += 1;
        } else {
            failed += 1;
        }
        if write {
            match &r {
                Ok(()) => written.push_str(&format!("{} pass\n", c.name)),
                Err(e) => {
                    let first = e.lines().next().unwrap_or("").chars().take(150).collect::<String>();
                    written.push_str(&format!("{} fail {first}\n", c.name));
                }
            }
            continue;
        }
        if only.is_some() {
            println!("{}: {:?}", c.name, r);
        }
        match (status.get(&c.name).copied(), &r) {
            (Some("pass"), Ok(())) | (Some("fail"), Err(_)) => {}
            (Some("pass"), Err(e)) => problems.push(format!("{} is listed as passing but fails: {e}", c.name)),
            (Some("fail"), Ok(())) => problems.push(format!("{} passes now; list it as `pass`", c.name)),
            (_, r) => problems.push(format!(
                "{} is not listed right ({})",
                c.name,
                if r.is_ok() { "passes" } else { "fails" }
            )),
        }
    }
    if only.is_none() {
        println!("templatesuite: {passed}/{total} pass, {failed} fail, {excluded} excluded");
    }
    if write {
        fs::write(common::root().join("tests/templatesuite_render.txt"), written).unwrap();
        return;
    }
    assert!(eligible > 0);
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n\n"));
}
