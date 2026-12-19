//! `freemarker.test.TemplateTest` (`test/TemplateTest.java`), the superclass of the JUnit classes that process
//! templates, as a Rust helper over [`Configuration`]: `assertOutput`, `assertOutputForNamed`,
//! `assertErrorContains`, `assertErrorContainsForNamed`, `addTemplate` and `addToDataModel`, with the configuration
//! settings the ported classes change (`createConfiguration` and the setters they call mid-test).
//!
//! The configuration is rebuilt for every assertion from the fields below, so a setter called mid-test (a field
//! assigned) applies to the next assertion, as it does in FreeMarker for templates not yet in its template cache.
//! Templates are parsed afresh each time (no template cache), which is what the ported tests observe because they
//! either never re-read a cached template after changing a setting or call `clearTemplateCache()` first.
//!
//! What `TemplateTest` sets on top of `createConfiguration()` (`applyEnvironmentIndependentDefaults`): locale en_US,
//! default encoding UTF-8 (templates are Rust strings already), time zone `GMT+1`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use freemarker::ast::{AutoEscapingPolicy, OutputFormat};
use freemarker::engine::error::ErrorPosition;
use freemarker::engine::{Configuration, Environment, LoadedTemplate, TemplateLoader};
use freemarker::lexer::{InterpolationSyntax, NamingConvention, jquote};
use freemarker::model::{Model, SimpleHash};
use freemarker::parser::{ParserConfig, TagSyntax};
use indexmap::IndexMap;

/// `Configuration.VERSION_2_3_*` as `Version.intValue()`.
pub const V_2_3_0: u32 = 2_003_000;
pub const V_2_3_20: u32 = 2_003_020;
pub const V_2_3_21: u32 = 2_003_021;
pub const V_2_3_22: u32 = 2_003_022;
pub const V_2_3_23: u32 = 2_003_023;
pub const V_2_3_24: u32 = 2_003_024;
pub const V_2_3_26: u32 = 2_003_026;
pub const V_2_3_27: u32 = 2_003_027;
pub const V_2_3_28: u32 = 2_003_028;
pub const V_2_3_29: u32 = 2_003_029;
pub const V_2_3_30: u32 = 2_003_030;
pub const V_2_3_31: u32 = 2_003_031;
pub const V_2_3_32: u32 = 2_003_032;

/// A failed `assertErrorContains`, as the ported test sees it.
#[derive(Debug, Clone)]
pub struct CaughtError {
    /// The exception class (`freemarker.core.ParseException`, `freemarker.core.InvalidReferenceException`, ...).
    pub class: String,
    /// `getMessageWithoutStackTop()` of a `TemplateException`, `getEditorMessage()` of a `ParseException`: what
    /// `assertErrorContains` searches.
    pub message: String,
    /// `getLineNumber()`, `getColumnNumber()` and the rest (`None`: not known).
    pub position: Option<ErrorPosition>,
}

/// A `ParseException` as `assertErrorContains` catches it.
pub fn caught_parse_error(e: &freemarker::ParseError) -> CaughtError {
    CaughtError {
        class: "freemarker.core.ParseException".into(),
        message: e.description.clone(),
        position: Some(ErrorPosition {
            template_name: e.template_name.clone(),
            template_source_name: e.template_name.clone(),
            line: e.line,
            column: e.column,
            end_line: e.end_line,
            end_column: e.end_column,
        }),
    }
}

/// A `TemplateException` (or another exception) as `assertErrorContains` catches it.
pub fn caught_template_error(e: &freemarker::TemplateError) -> CaughtError {
    CaughtError { class: e.class.clone(), message: e.description.clone(), position: e.position.as_deref().cloned() }
}

pub struct TemplateTest {
    /// `incompatible_improvements` (`createConfiguration()`: `new Configuration(VERSION_2_3_0)` by default).
    pub incompatible_improvements: u32,
    /// `output_format` (`UndefinedOutputFormat` by default).
    pub output_format: OutputFormat,
    /// `auto_escaping_policy`.
    pub auto_escaping_policy: AutoEscapingPolicy,
    /// `recognize_standard_file_extensions`; `None`: not set, so it follows incompatible_improvements (on from
    /// 2.3.24).
    pub recognize_standard_file_extensions: Option<bool>,
    /// `template_configurations` made of `ConditionalTemplateConfigurationFactory(FileNameGlobMatcher(glob), tc)`
    /// whose `TemplateConfiguration` sets only `output_format`. They apply to templates got by name
    /// (`getTemplate`), not to `new Template(...)`; no ported test makes an ad-hoc template whose name matches.
    pub template_configurations: Vec<(String, OutputFormat)>,
    /// `whitespace_stripping` (on by default).
    pub whitespace_stripping: bool,
    /// `tag_syntax` (angle bracket by default).
    pub tag_syntax: TagSyntax,
    /// `interpolation_syntax` (legacy by default).
    pub interpolation_syntax: InterpolationSyntax,
    /// `tab_size` (8 by default).
    pub tab_size: i32,
    /// `strict_syntax` (on by default).
    pub strict_syntax: bool,
    /// `naming_convention` (auto-detect by default).
    pub naming_convention: NamingConvention,
    /// `output_encoding` (`None`: not set).
    pub output_encoding: Option<String>,
    /// `url_escaping_charset` (`None`: not set).
    pub url_escaping_charset: Option<String>,
    /// `locale` (`None`: `TemplateTest`'s en_US).
    pub locale: Option<java_compat::text::Locale>,
    /// `setSharedVariable`.
    pub shared: Vec<(String, Model)>,
    /// `number_format` (`None`: the default, "number").
    pub number_format: Option<String>,
    /// `boolean_format` (`None`: the default, "true,false").
    pub boolean_format: Option<String>,
    /// `time_zone` (`None`: `TemplateTest`'s `GMT+1`).
    pub time_zone: Option<java_compat::util::TimeZone>,
    /// `time_format` (`None`: the default, "").
    pub time_format: Option<String>,
    /// `date_format` (`None`: the default, "").
    pub date_format: Option<String>,
    /// `datetime_format` (`None`: the default, "").
    pub datetime_format: Option<String>,
    /// `sql_date_and_time_time_zone` (`None`: the default, `null`).
    pub sql_date_and_time_time_zone: Option<java_compat::util::TimeZone>,
    /// `fallback_on_null_loop_variable` (on by default).
    pub fallback_on_null_loop_variable: bool,
    /// `c_format` (`None`: not set, so it follows incompatible_improvements).
    pub c_format: Option<freemarker::engine::numfmt::CFormat>,
    /// `addAutoInclude`.
    pub auto_includes: Vec<String>,
    /// `addAutoImport(namespace, name)`.
    pub auto_imports: Vec<(String, String)>,
    /// `truncate_builtin_algorithm` (`None`: the default, `ASCII_INSTANCE`).
    pub truncate_builtin_algorithm: Option<freemarker::engine::truncate::DefaultTruncateBuiltinAlgorithm>,
    /// `StringTemplateLoader` contents (`addTemplate`).
    templates: HashMap<String, String>,
    /// `ClassTemplateLoader(getClass(), "")` after the string loader (`ExamplesTest`): the directory of the class's
    /// resources, read unmodified from `upstream/`.
    pub class_resources: Option<PathBuf>,
    /// A loader after the string loader (`MultiTemplateLoader(StringTemplateLoader, extra)`), shared with the test.
    pub extra_loader: Option<Rc<dyn TemplateLoader>>,
    /// `getDataModel()`: `None` is `null` (`createDataModel()`'s default), until `addToDataModel`.
    data_model: Option<IndexMap<String, Model>>,
}

impl Default for TemplateTest {
    fn default() -> TemplateTest {
        TemplateTest::new(V_2_3_0)
    }
}

/// `MultiTemplateLoader(StringTemplateLoader, ClassTemplateLoader)` or the `StringTemplateLoader` alone.
struct Loader {
    templates: HashMap<String, String>,
    class_resources: Option<PathBuf>,
    extra: Option<Rc<dyn TemplateLoader>>,
}

impl Loader {
    fn class_resource(&self, name: &str) -> Option<PathBuf> {
        let p = self.class_resources.as_ref()?.join(name);
        p.is_file().then_some(p)
    }
}

impl TemplateLoader for Loader {
    fn load(&self, name: &str) -> Option<String> {
        if let Some(s) = self.templates.get(name) {
            return Some(s.clone());
        }
        if let Some(p) = self.class_resource(name) {
            return Some(crate::common::read_template(&p));
        }
        self.extra.as_ref()?.load(name)
    }
    fn find(&self, name: &str) -> bool {
        self.templates.contains_key(name)
            || self.class_resource(name).is_some()
            || self.extra.as_ref().is_some_and(|l| l.find(name))
    }
    /// `StringTemplateLoader` text as it is; class resources and the extra loader read in `encoding`.
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        if let Some(s) = self.templates.get(name) {
            return Some(Ok(s.clone()));
        }
        if let Some(p) = self.class_resource(name) {
            let bytes = std::fs::read(p).ok()?;
            return Some(
                freemarker::engine::url::java_new_string(&bytes, encoding).ok_or_else(|| encoding.to_string()),
            );
        }
        self.extra.as_ref()?.load_in(name, encoding)
    }
}

/// `FileNameGlobMatcher`: `*` and `?` match within the last path step.
fn glob_matches(glob: &str, name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    let mut re = String::from("^");
    for c in glob.chars() {
        match c {
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    regex::Regex::new(&re).unwrap().is_match(file)
}

/// The settings a template's `ParserConfiguration` takes from the configuration.
#[derive(Clone)]
struct ParserSettings {
    incompatible_improvements: u32,
    output_format: OutputFormat,
    auto_escaping_policy: AutoEscapingPolicy,
    recognize_standard_file_extensions: Option<bool>,
    template_configurations: Vec<(String, OutputFormat)>,
    whitespace_stripping: bool,
    tag_syntax: TagSyntax,
    interpolation_syntax: InterpolationSyntax,
    tab_size: i32,
    strict_syntax: bool,
    naming_convention: NamingConvention,
}

impl ParserSettings {
    /// `via_cache`: got by name (`getTemplate`), so the template configurations apply.
    fn parser_config(&self, name: &str, via_cache: bool) -> ParserConfig {
        let mut pc = ParserConfig {
            incompatible_improvements: self.incompatible_improvements,
            output_format: self.output_format.clone(),
            auto_escaping_policy: self.auto_escaping_policy,
            recognize_standard_file_extensions: self
                .recognize_standard_file_extensions
                .unwrap_or(self.incompatible_improvements >= V_2_3_24),
            whitespace_stripping: self.whitespace_stripping,
            tag_syntax: self.tag_syntax,
            interpolation_syntax: self.interpolation_syntax,
            tab_size: self.tab_size,
            strict_syntax: self.strict_syntax,
            naming_convention: self.naming_convention,
        };
        if via_cache {
            for (glob, of) in &self.template_configurations {
                if glob_matches(glob, name) {
                    pc.output_format = of.clone();
                }
            }
        }
        pc
    }
}

impl TemplateTest {
    /// `new Configuration(incompatibleImprovements)` with `TemplateTest`'s environment-independent defaults.
    pub fn new(incompatible_improvements: u32) -> TemplateTest {
        TemplateTest {
            incompatible_improvements,
            output_format: OutputFormat::Undefined,
            auto_escaping_policy: AutoEscapingPolicy::EnableIfDefault,
            recognize_standard_file_extensions: None,
            template_configurations: Vec::new(),
            whitespace_stripping: true,
            tag_syntax: TagSyntax::AngleBracket,
            interpolation_syntax: InterpolationSyntax::Legacy,
            tab_size: 8,
            strict_syntax: true,
            naming_convention: NamingConvention::AutoDetect,
            output_encoding: None,
            url_escaping_charset: None,
            locale: None,
            shared: Vec::new(),
            number_format: None,
            boolean_format: None,
            time_zone: None,
            time_format: None,
            date_format: None,
            datetime_format: None,
            sql_date_and_time_time_zone: None,
            fallback_on_null_loop_variable: true,
            c_format: None,
            auto_includes: Vec::new(),
            auto_imports: Vec::new(),
            truncate_builtin_algorithm: None,
            templates: HashMap::new(),
            class_resources: None,
            extra_loader: None,
            data_model: None,
        }
    }

    /// `addTemplate(name, content)`.
    pub fn add_template(&mut self, name: &str, content: &str) {
        self.templates.insert(name.to_string(), content.to_string());
    }

    /// `addToDataModel(name, value)`.
    pub fn add_to_data_model(&mut self, name: &str, value: Model) {
        self.data_model.get_or_insert_with(IndexMap::new).insert(name.to_string(), value);
    }

    /// `createDataModel()` returning `createCommonTestValuesDataModel()` (plus what the class adds with
    /// [`TemplateTest::add_to_data_model`]): a `HashMap` the `DefaultObjectWrapper` 2.3.0 wraps.
    pub fn use_common_test_values_data_model(&mut self) {
        for (k, v) in common_test_values_data_model() {
            self.add_to_data_model(&k, v);
        }
    }

    fn loader(&self) -> Loader {
        Loader {
            templates: self.templates.clone(),
            class_resources: self.class_resources.clone(),
            extra: self.extra_loader.clone(),
        }
    }

    fn parser_settings(&self) -> ParserSettings {
        ParserSettings {
            incompatible_improvements: self.incompatible_improvements,
            output_format: self.output_format.clone(),
            auto_escaping_policy: self.auto_escaping_policy,
            recognize_standard_file_extensions: self.recognize_standard_file_extensions,
            template_configurations: self.template_configurations.clone(),
            whitespace_stripping: self.whitespace_stripping,
            tag_syntax: self.tag_syntax,
            interpolation_syntax: self.interpolation_syntax,
            tab_size: self.tab_size,
            strict_syntax: self.strict_syntax,
            naming_convention: self.naming_convention,
        }
    }

    /// The `ParserConfiguration` of `new Template(null, ftl, getConfiguration())`.
    pub fn parser_config(&self) -> ParserConfig {
        self.parser_settings().parser_config("", false)
    }

    /// The `Configuration` as it stands.
    pub fn configuration(&self) -> Configuration {
        let mut cfg = Configuration::keycloak(Box::new(self.loader()));
        cfg.incompatible_improvements = self.incompatible_improvements;
        let settings = self.parser_settings();
        cfg.parser_config = Box::new(move |name| settings.parser_config(name, true));
        cfg.locale = self.locale.clone().unwrap_or_else(freemarker::engine::numfmt::default_locale);
        cfg.output_encoding = self.output_encoding.clone();
        cfg.url_escaping_charset = self.url_escaping_charset.clone();
        cfg.time_zone = self.time_zone.clone().unwrap_or_else(|| java_compat::util::TimeZone::get("GMT+1"));
        if let Some(nf) = &self.number_format {
            cfg.number_format = nf.clone();
        }
        if let Some(bf) = &self.boolean_format {
            cfg.boolean_format = bf.clone();
        }
        if let Some(tf) = &self.time_format {
            cfg.time_format = tf.clone();
        }
        if let Some(df) = &self.date_format {
            cfg.date_format = df.clone();
        }
        if let Some(dtf) = &self.datetime_format {
            cfg.datetime_format = dtf.clone();
        }
        cfg.sql_date_and_time_time_zone = self.sql_date_and_time_time_zone.clone();
        cfg.fallback_on_null_loop_variable = self.fallback_on_null_loop_variable;
        cfg.c_format = self.c_format;
        cfg.auto_includes = self.auto_includes.clone();
        cfg.auto_imports = self.auto_imports.clone();
        if let Some(a) = &self.truncate_builtin_algorithm {
            cfg.truncate_builtin_algorithm = a.clone();
        }
        for (k, v) in &self.shared {
            cfg.shared.insert(k.clone(), v.clone());
        }
        cfg
    }

    fn data_model(&self) -> Model {
        let h = SimpleHash::new();
        if let Some(dm) = &self.data_model {
            for (k, v) in dm {
                h.put(k, v.clone());
            }
        }
        Rc::new(h)
    }

    /// `new Template(name, ftl, cfg)` then `process(getDataModel(), out)`; a parse error is `Err` with the
    /// `ParseException`'s editor message.
    fn process_source(&self, name: Option<&str>, ftl: &str) -> Result<String, CaughtError> {
        let pc = self.parser_settings().parser_config(name.unwrap_or(""), false);
        let parsed = freemarker::parse(ftl, name, &pc).map_err(|e| caught_parse_error(&e))?;
        let cfg = self.configuration();
        let t = LoadedTemplate::new(name.unwrap_or(""), parsed, ftl);
        let mut env = Environment::new(&cfg, t, self.data_model());
        env.process().map_err(|e| caught_template_error(&e))
    }

    /// `cfg.getTemplate(name)` then `process(getDataModel(), out)`.
    fn process_named(&self, name: &str) -> Result<String, CaughtError> {
        let loader = self.loader();
        // A name found only through localized lookup (`main.ftl` as `main_en.ftl`) is left to the configuration.
        if let Some(source) = loader.load(name)
            && let Err(e) = freemarker::parse(&source, Some(name), &self.parser_settings().parser_config(name, true))
        {
            return Err(caught_parse_error(&e));
        }
        let cfg = self.configuration();
        cfg.process(name, self.data_model()).map_err(|e| caught_template_error(&e))
    }

    /// `getOutput(ftl)`: a nameless template's output.
    pub fn get_output(&self, ftl: &str) -> Result<String, CaughtError> {
        self.process_source(None, ftl)
    }

    /// `new Template(name, ftl, cfg)` then `process(getDataModel(), out)`: its output, or the error (a
    /// `ParseException` if it didn't parse).
    pub fn get_output_of_template(&self, name: Option<&str>, ftl: &str) -> Result<String, CaughtError> {
        self.process_source(name, ftl)
    }

    /// `assertOutput(ftl, expectedOut)`: a nameless template (`new Template(null, ftl, cfg)`).
    #[track_caller]
    pub fn assert_output(&self, ftl: &str, expected_out: &str) {
        match self.process_source(None, ftl) {
            Ok(out) => assert_eq!(out, expected_out, "template: {ftl}"),
            Err(e) => panic!("template {} failed with {}:\n{}", jquote(ftl), e.class, e.message),
        }
    }

    /// `assertOutput(new Template(name, ftl, cfg), expectedOut)`: an ad-hoc template, named or not.
    #[track_caller]
    pub fn assert_output_of_template(&self, name: Option<&str>, ftl: &str, expected_out: &str) {
        match self.process_source(name, ftl) {
            Ok(out) => assert_eq!(out, expected_out, "template: {ftl}"),
            Err(e) => panic!("template {} failed with {}:\n{}", jquote(ftl), e.class, e.message),
        }
    }

    /// `assertOutputForNamed(name, expectedOut)`.
    #[track_caller]
    pub fn assert_output_for_named(&self, name: &str, expected_out: &str) {
        match self.process_named(name) {
            Ok(out) => assert_eq!(out, expected_out, "template: {name}"),
            Err(e) => panic!("template {name} failed with {}:\n{}", e.class, e.message),
        }
    }

    /// `assertOutputForNamed(name)`: the expected output is the class resource `name + ".out"` without its copyright
    /// comment (`TestUtil.removeTxtCopyrightComment`); line breaks are normalised on both sides.
    #[track_caller]
    pub fn assert_output_for_named_resource(&self, name: &str) {
        let dir = self.class_resources.as_ref().expect("class resources");
        let p = dir.join(format!("{name}.out"));
        let expected = crate::common::remove_txt_copyright_comment(&crate::common::read_template(&p));
        match self.process_named(name) {
            Ok(out) => assert_eq!(normalize_new_lines(&out), normalize_new_lines(&expected), "template: {name}"),
            Err(e) => panic!("template {name} failed with {}:\n{}", e.class, e.message),
        }
    }

    /// `assertErrorContains(ftl, expectedSubstrings...)`: the template is named "adhoc".
    #[track_caller]
    pub fn assert_error_contains(&self, ftl: &str, expected_substrings: &[&str]) -> CaughtError {
        let r = self.process_source(Some("adhoc"), ftl);
        check_error(ftl, r, None, expected_substrings)
    }

    /// `assertErrorContains(ftl, exceptionClass, expectedSubstrings...)`.
    #[track_caller]
    pub fn assert_error_contains_class(&self, ftl: &str, class: &str, expected_substrings: &[&str]) -> CaughtError {
        let r = self.process_source(Some("adhoc"), ftl);
        check_error(ftl, r, Some(class), expected_substrings)
    }

    /// `assertErrorContainsForNamed(name, expectedSubstrings...)`.
    #[track_caller]
    pub fn assert_error_contains_for_named(&self, name: &str, expected_substrings: &[&str]) -> CaughtError {
        let r = self.process_named(name);
        check_error(name, r, None, expected_substrings)
    }
}

/// `TemplateTest.assertErrorContains`'s checks: the template had to fail, with an exception of `class` if given
/// (compared by name, except that `TemplateException` stands for all its subclasses: no other class a ported test
/// names has subclasses FreeMarker throws), whose message contains every
/// substring (`assertContainsAll`; a `\!` prefix means it must not).
#[track_caller]
fn check_error(
    what: &str,
    r: Result<String, CaughtError>,
    class: Option<&str>,
    expected_substrings: &[&str],
) -> CaughtError {
    let e = match r {
        Ok(out) => panic!("The tempalte had to fail: {what}\noutput: {out}"),
        Err(e) => e,
    };
    if let Some(c) = class {
        let full = if c.contains('.') { c.to_string() } else { format!("freemarker.core.{c}") };
        if full == "freemarker.template.TemplateException" {
            // `instanceOf(TemplateException.class)`: any template exception subclass, but not a `ParseException`.
            assert_ne!(e.class, "freemarker.core.ParseException", "exception class of {what}:\n{}", e.message);
        } else {
            assert_eq!(e.class, full, "exception class of {what}:\n{}", e.message);
        }
    }
    for needle in expected_substrings {
        if let Some(net) = needle.strip_prefix("\\!") {
            assert!(
                !e.message.contains(net),
                "The message shouldn't contain substring {}:\n{}",
                jquote(net),
                e.message
            );
        } else {
            assert!(
                e.message.contains(needle),
                "The message didn't contain substring {} ({what}):\n{}",
                jquote(needle),
                e.message
            );
        }
    }
    e
}

/// `TemplateTest.normalizeNewLines`.
fn normalize_new_lines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// `TemplateTest.createCommonTestValuesDataModel()`, each value as `DefaultObjectWrapper` 2.3.0 wraps it.
pub fn common_test_values_data_model() -> Vec<(String, Model)> {
    use freemarker::beans::{JavaValue, wrap};
    use freemarker::number::Number;
    let w = |v: JavaValue| wrap(v).unwrap().unwrap();
    vec![
        (
            "map".into(),
            w(JavaValue::Map {
                entries: vec![(JavaValue::String("key".into()), JavaValue::String("value".into()))],
                sorted: false,
            }),
        ),
        ("list".into(), w(JavaValue::List(vec![JavaValue::String("item".into())]))),
        ("s".into(), w(JavaValue::String("text".into()))),
        ("n".into(), w(JavaValue::Number(Number::Int(1)))),
        ("b".into(), w(JavaValue::Boolean(true))),
        ("bean".into(), test_bean()),
    ]
}

/// `TemplateTest.TestBean`, a POJO the `DefaultObjectWrapper` 2.3.0 wraps as a `StringModel`; its fields keep their
/// initial values (no ported test calls a setter).
pub fn test_bean() -> Model {
    use freemarker::beans::{Bean, JClass, JavaValue};
    use freemarker::number::Number;
    const CLASS: &str = "freemarker.test.TemplateTest$TestBean";
    Bean::new(CLASS, format!("{CLASS}@6d06d69c"))
        .getter("getX", JClass::PrimInt, || Ok(JavaValue::Number(Number::Int(0))))
        .void_method("setX", &[JClass::PrimInt], false, |_| Ok(()))
        .getter("isB", JClass::PrimBoolean, || Ok(JavaValue::Boolean(false)))
        .void_method("setB", &[JClass::PrimBoolean], false, |_| Ok(()))
        .method("intM", &[], false, JClass::PrimInt, |_| Ok(JavaValue::Number(Number::Int(1))))
        .method("intMP", &[JClass::PrimInt], false, JClass::PrimInt, |a| Ok(a[0].clone()))
        .void_method("voidM", &[], false, |_| Ok(()))
        .model()
}
