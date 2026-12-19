//! The template engine: `Configuration`, `Environment` and the directives, as FreeMarker 2.3.32 executes the tree
//! [`crate::parser`] builds (`TemplateElement.accept`, `Environment.visit`), under Keycloak's configuration by default.

pub mod builtins;
pub mod core_locale_utils;
pub mod dates;
pub mod describe;
pub mod dynamic;
pub mod error;
pub mod eval;
pub mod numfmt;
pub mod optional_template;
pub mod regex;
pub mod streams;
pub mod template_name;
pub mod truncate;
pub mod url;
pub mod utility;

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::ast::{Element, ElementKind, Expr, ExprKind, OutputFormat, Scope};
use crate::engine::error::{Desc, ErrorPosition, StackEntry, TemplateError, Tip};
use crate::lexer::jquote;
use crate::model::*;
use crate::number::Number;
use crate::parser::{ParserConfig, Template, TemplateParseError};

/// Where templates come from (`TemplateLoader`): the source text of a root-based, normalized name.
pub trait TemplateLoader {
    fn load(&self, name: &str) -> Option<String>;
    /// `findTemplateSource(name) != null`: whether the template exists, asked by the lookup for each name it tries
    /// before the found one is read ([`TemplateLoader::load_in`], `getReader`).
    fn find(&self, name: &str) -> bool {
        self.load(name).is_some()
    }
    /// `getReader(templateSource, encoding)`: the source read in the charset `encoding` (`Err`: the JDK doesn't know
    /// the charset; the message of its `UnsupportedEncodingException`). By default `load`'s text is taken for the
    /// UTF-8 bytes it was decoded from and those bytes are decoded in `encoding`, as a loader over files or URLs
    /// reads.
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        let text = self.load(name)?;
        if is_utf8(encoding) {
            return Some(Ok(text));
        }
        Some(url::java_new_string(text.as_bytes(), encoding).ok_or_else(|| encoding.to_string()))
    }
    /// `toString()`, as "Template not found" messages show it ("The name was interpreted by this TemplateLoader:").
    fn describe(&self) -> String {
        "TemplateLoader".into()
    }
}

/// Whether a charset name is UTF-8's (Java's canonical name and aliases).
fn is_utf8(charset: &str) -> bool {
    ["UTF-8", "UTF8", "UNICODE-1-1-UTF-8"].iter().any(|n| n.eq_ignore_ascii_case(charset))
}

/// Templates under a directory, read as UTF-8 with malformed input replaced (Keycloak's `URLTemplateLoader`), or in
/// the charset asked for.
pub struct DirLoader(pub PathBuf);

impl DirLoader {
    fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        let p = self.0.join(name);
        if !p.is_file() {
            return None;
        }
        std::fs::read(p).ok()
    }
}

impl TemplateLoader for DirLoader {
    fn find(&self, name: &str) -> bool {
        self.0.join(name).is_file()
    }
    fn load(&self, name: &str) -> Option<String> {
        self.bytes(name).map(|b| String::from_utf8_lossy(&b).into_owned())
    }
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        let b = self.bytes(name)?;
        Some(url::java_new_string(&b, encoding).ok_or_else(|| encoding.to_string()))
    }
}

/// Templates held in memory.
#[derive(Default)]
pub struct MapLoader(pub HashMap<String, String>);

impl TemplateLoader for MapLoader {
    fn find(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }
    fn load(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }
    /// `StringTemplateLoader.getReader`: the text as it is, whatever the encoding.
    fn load_in(&self, name: &str, _encoding: &str) -> Option<Result<String, String>> {
        self.load(name).map(Ok)
    }
}

/// `MultiTemplateLoader`: the first loader that has the template.
pub struct MultiLoader(pub Vec<Box<dyn TemplateLoader>>);

impl TemplateLoader for MultiLoader {
    fn find(&self, name: &str) -> bool {
        self.0.iter().any(|l| l.find(name))
    }
    fn load(&self, name: &str) -> Option<String> {
        self.0.iter().find_map(|l| l.load(name))
    }
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        self.0.iter().find_map(|l| l.load_in(name, encoding))
    }
    fn describe(&self) -> String {
        let parts: Vec<String> =
            self.0.iter().enumerate().map(|(i, l)| format!("loader{} = {}", i + 1, l.describe())).collect();
        format!("MultiTemplateLoader({})", parts.join(", "))
    }
}

/// A loader with the `toString()` its Java counterpart would have.
pub struct NamedLoader(pub Box<dyn TemplateLoader>, pub String);

impl TemplateLoader for NamedLoader {
    fn find(&self, name: &str) -> bool {
        self.0.find(name)
    }
    fn load(&self, name: &str) -> Option<String> {
        self.0.load(name)
    }
    fn load_in(&self, name: &str, encoding: &str) -> Option<Result<String, String>> {
        self.0.load_in(name, encoding)
    }
    fn describe(&self) -> String {
        self.1.clone()
    }
}

/// `TemplateDirectiveModel`: a user-defined directive implemented in Rust.
pub trait DirectiveModel {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow>;
}

/// `TemplateTransformModel`: a filter over the output of its nested content (`<#transform t>` or `<@t>`), implemented
/// in Rust. `Environment.visitAndTransform` asks it for a writer (`getWriter(out, args)`, where it checks the
/// arguments and may already write), renders the body into that writer, and closes it. A port gets the named
/// arguments (positional arguments and loop variables are ignored, as FreeMarker ignores them) and does the three
/// steps itself: typically [`DirectiveCall::render_body_to_string`], then [`DirectiveCall::write`] of the filtered
/// text, which is what the writer would have passed on.
pub trait TransformModel {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow>;
}

/// What a [`DirectiveModel`] gets: its parameters, loop variables to set, and its nested content.
pub struct DirectiveCall<'e, 'c> {
    pub env: &'e mut Environment<'c>,
    pub params: Vec<(String, Option<Model>)>,
    pub loop_vars: Vec<Option<Model>>,
    pub(crate) body: Option<(*const Element, TRef)>,
    pub(crate) body_params: Option<Rc<RefCell<Vec<(String, Option<Model>)>>>>,
}

impl DirectiveCall<'_, '_> {
    pub fn has_body(&self) -> bool {
        self.body.is_some()
    }

    /// `TemplateDirectiveBody.render(env.getOut())`, with the loop variables set so far.
    pub fn render_body(&mut self) -> Result<(), Flow> {
        if let Some(vars) = &self.body_params {
            let mut v = vars.borrow_mut();
            for (i, slot) in v.iter_mut().enumerate() {
                slot.1 = self.loop_vars.get(i).cloned().flatten();
            }
        }
        if let Some((e, t)) = self.body.clone() {
            let e = unsafe { &*e };
            self.env.visit_children(e, &t)?;
        }
        Ok(())
    }

    /// Renders the body into a string instead of the output.
    pub fn render_body_to_string(&mut self) -> Result<String, Flow> {
        self.env.outs.push(String::new());
        let r = self.render_body();
        let s = self.env.outs.pop().unwrap();
        r.map(|_| s)
    }

    pub fn write(&mut self, s: &str) {
        self.env.write(s);
    }

    /// `EvalUtil.coerceModelToPlainText(value, null, null, env)`: a number, date, string or boolean argument as the
    /// text `${...}` would print.
    pub fn coerce_to_plain_text(&self, value: &Model) -> Result<String, Flow> {
        if let Some(n) = value.as_number() {
            let n = n.get_as_number().map_err(|e| self.env.model_error(e))?;
            return self.env.format_number(&n, None);
        }
        match self.env.coerce_textual_common(value, None, false)? {
            Some(s) => Ok(s),
            None => Err(self.env.model_error(ModelError::new(format!(
                "Expected a string or something automatically convertible to string (number, date or boolean), but \
                 this has evaluated to {}.",
                crate::model::ftl_type_description(Some(value.as_ref()))
            )))),
        }
    }

    pub fn param(&self, name: &str) -> Option<&Model> {
        self.params.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.as_ref())
    }

    /// A `TemplateModelException` with `message` (what a directive or transform throws when its arguments are wrong).
    pub fn model_error(&mut self, message: &str) -> Flow {
        self.env.model_error(ModelError::new(message))
    }

    /// An error as a `_MiscTemplateException` thrown by the directive.
    pub fn error(&mut self, message: &str) -> Flow {
        self.env.misc_error(Desc::new(message))
    }

    /// An error of the given `TemplateException` subclass thrown by the directive.
    pub fn error_with_class(&mut self, class: &str, message: &str) -> Flow {
        self.env.error(class, Desc::new(message))
    }
}

/// How execution leaves an element: an error, or FreeMarker's flow-control exceptions.
#[derive(Debug)]
pub enum Flow {
    Error(Box<TemplateError>),
    Break,
    Continue,
    Return,
    Stop,
}

impl From<TemplateError> for Flow {
    fn from(e: TemplateError) -> Flow {
        Flow::Error(Box::new(e))
    }
}

pub type R<T> = Result<T, Flow>;

/// The settings of a `Configuration` the engine reads.
pub struct Configuration {
    pub loader: Box<dyn TemplateLoader>,
    /// The parser settings for a template name (Keycloak: HTML output format for `*.ftl`).
    pub parser_config: Box<dyn Fn(&str) -> ParserConfig>,
    pub incompatible_improvements: u32,
    /// `boolean_format`; "true,false" is the legacy default that refuses to format.
    pub boolean_format: String,
    /// `Configuration.setSharedVariable`.
    pub shared: IndexMap<String, Model>,
    /// `number_format` ("number": the locale's `NumberFormat.getNumberInstance`).
    pub number_format: String,
    /// `locale`: the JVM's default locale (en_US in Keycloak's image), with JDK 21's locale data.
    pub locale: java_compat::text::Locale,
    /// `output_encoding` (`None`: `null`, Keycloak's).
    pub output_encoding: Option<String>,
    /// `url_escaping_charset` (`None`: `null`, Keycloak's).
    pub url_escaping_charset: Option<String>,
    /// The charset [`Configuration::process`] reads its template in (Keycloak's `getTemplate(name, "UTF-8")`); the
    /// templates it includes or imports without an `encoding` inherit their includer's.
    pub encoding: String,
    /// `classic_compatible` as `getClassicCompatibleAsInt()`: 0 (`false`, Keycloak's), 1 (`true`) or 2 (`true`, also
    /// emulating early 2.x's bean-wrapped booleans). A template can change it with `#setting`.
    pub classic_compatible: u8,
    /// `localized_lookup` (`true`, Keycloak's): templates are looked up with the locale's variations of their name
    /// first (`TemplateLookupStrategy.DEFAULT_2_3_0`), in the configuration's locale for the processed one and the
    /// environment's for the ones it includes or imports.
    pub localized_lookup: bool,
    /// `auto_import`s: (namespace, template name).
    pub auto_imports: Vec<(String, String)>,
    /// `auto_include`s: template names, included after the auto-imports (`Environment.doAutoImportsAndIncludes`).
    pub auto_includes: Vec<String>,
    /// `time_zone`: the JVM's default zone (GMT in Keycloak's image).
    pub time_zone: java_compat::util::TimeZone,
    /// `sql_date_and_time_time_zone` (`None`: `null`, the same as `time_zone`).
    pub sql_date_and_time_time_zone: Option<java_compat::util::TimeZone>,
    /// `date_format`, `time_format`, `datetime_format` ("": the locale's medium style).
    pub date_format: String,
    pub time_format: String,
    pub datetime_format: String,
    /// The classes `?new` can instantiate, by name (the class path under FreeMarker's default, unrestricted
    /// `new_builtin_class_resolver`): FreeMarker's own `TemplateModel`s, [`utility::standard_classes`]; a host adds
    /// its own.
    pub classes: IndexMap<String, utility::Constructor>,
    /// `truncate_builtin_algorithm`: what `?truncate` and its variants use (`DefaultTruncateBuiltinAlgorithm.
    /// ASCII_INSTANCE` by default).
    pub truncate_builtin_algorithm: truncate::DefaultTruncateBuiltinAlgorithm,
    /// `fallback_on_null_loop_variable` (`true` by default): whether reading a loop variable whose value is `null`
    /// falls back to a variable of the same name in a higher scope, as before 2.3.29.
    pub fallback_on_null_loop_variable: bool,
    /// `c_format`; `None`: not set, so `getDefaultCFormat(incompatible_improvements)` (`legacy` below 2.3.32).
    pub c_format: Option<numfmt::CFormat>,
}

/// `Configuration.loadBuiltInSharedVariables`: the utility transforms every `new Configuration()` shares.
fn builtin_shared_variables() -> IndexMap<String, Model> {
    use utility::{CaptureOutput, HtmlEscape, NormalizeNewlines, StandardCompress, XmlEscape};
    let mut m: IndexMap<String, Model> = IndexMap::new();
    m.insert("capture_output".into(), Rc::new(CaptureOutput));
    m.insert("compress".into(), Rc::new(StandardCompress));
    m.insert("html_escape".into(), Rc::new(HtmlEscape));
    m.insert("normalize_newlines".into(), Rc::new(NormalizeNewlines));
    m.insert("xml_escape".into(), Rc::new(XmlEscape));
    m
}

impl Configuration {
    /// Keycloak 26.5.3's `DefaultFreeMarkerProvider`: `new Configuration()` with `HTMLOutputFormat` for `*.ftl`.
    pub fn keycloak(loader: Box<dyn TemplateLoader>) -> Configuration {
        Configuration {
            loader,
            parser_config: Box::new(ParserConfig::keycloak),
            incompatible_improvements: 2_003_000,
            boolean_format: "true,false".into(),
            shared: builtin_shared_variables(),
            number_format: "number".into(),
            locale: numfmt::default_locale(),
            output_encoding: None,
            url_escaping_charset: None,
            encoding: "UTF-8".into(),
            classic_compatible: 0,
            localized_lookup: true,
            auto_imports: Vec::new(),
            auto_includes: Vec::new(),
            time_zone: java_compat::util::TimeZone::default_zone(),
            sql_date_and_time_time_zone: None,
            date_format: String::new(),
            time_format: String::new(),
            datetime_format: String::new(),
            classes: utility::standard_classes(),
            truncate_builtin_algorithm: truncate::DefaultTruncateBuiltinAlgorithm::ascii_instance(),
            fallback_on_null_loop_variable: true,
            c_format: None,
        }
    }

    /// `cfg.getTemplate(name, "UTF-8")` (the [`Configuration::encoding`]), then `template.process(dataModel, out)`.
    pub fn process(&self, name: &str, data_model: Model) -> Result<String, TemplateError> {
        self.process_with_cache(&mut HashMap::new(), name, data_model)
    }

    /// [`Configuration::process`] with the parsed templates kept in `cache` across calls: a template found there is
    /// not read or parsed again, one loaded is added (the template cache of a long-lived `Configuration`). The
    /// caller owns the lifetime: it must use one `cache` per loader (theme) and drop it to see changed sources.
    pub fn process_with_cache(
        &self,
        cache: &mut HashMap<String, TRef>,
        name: &str,
        data_model: Model,
    ) -> Result<String, TemplateError> {
        let template = self.get_template_cached(cache, name, None, None, true).map_err(|e| e.error)?;
        let mut env = Environment::new(self, template, data_model);
        env.cache = std::mem::take(cache);
        let result = env.process();
        *cache = std::mem::take(&mut env.cache);
        result
    }

    /// `getTemplate(name, locale, customLookupCondition = null, encoding, parseAsFTL, ignoreMissing)`; `None` locale
    /// and encoding are the configuration's ([`Configuration::locale`], [`Configuration::encoding`]). A missing
    /// template is `Ok(None)` with `ignore_missing`, else a `TemplateNotFoundException`. Nothing is cached between
    /// calls (as after `clearTemplateCache()`).
    pub fn get_template(
        &self,
        name: &str,
        locale: Option<&java_compat::text::Locale>,
        encoding: Option<&str>,
        parse: bool,
        ignore_missing: bool,
    ) -> Result<Option<TRef>, TemplateLoadError> {
        match self.get_template_cached(&mut HashMap::new(), name, locale, encoding, parse) {
            Ok(t) => Ok(Some(t)),
            Err(e) if ignore_missing && e.error.class == NOT_FOUND => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn get_template_cached(
        &self,
        cache: &mut HashMap<String, TRef>,
        name: &str,
        locale: Option<&java_compat::text::Locale>,
        encoding: Option<&str>,
        parse: bool,
    ) -> Result<TRef, TemplateLoadError> {
        let locale = locale.unwrap_or(&self.locale);
        let encoding = encoding.unwrap_or(&self.encoding);
        match load_template(self, cache, name, locale, encoding, parse)? {
            Ok(t) => Ok(t),
            Err(missing) => Err(TemplateLoadError {
                error: not_found(self, name, &missing),
                template_name: Some(missing.normalized_name.unwrap_or_else(|| name.to_string())),
            }),
        }
    }
}

/// A parsed template with what the engine precomputes from it.
pub struct LoadedTemplate {
    /// The (root-based) name it was looked up by.
    pub name: String,
    /// Boxed so that element addresses (the root's included) stay put when the struct moves.
    pub parsed: Box<Template>,
    /// The `#macro`/`#function` elements by name, the last definition winning (`Template.getMacros()`).
    pub macros: Vec<*const Element>,
    /// Element → enclosing macro (name, is function), for stack trace locations.
    pub enclosing_macro: HashMap<*const Element, (String, bool)>,
    /// The source lines (`Template.lines`: line terminators kept, tabs expanded), as UTF-16 code units.
    pub lines: Vec<Vec<u16>>,
    /// `Template.getEncoding()`: the charset its source was read in (`None`: not known).
    pub encoding: Option<String>,
    /// `Template.getLocale()` of a template got by name: the locale it was looked up with (`None`: not known).
    pub locale: Option<java_compat::text::Locale>,
}

pub type TRef = Rc<LoadedTemplate>;

impl LoadedTemplate {
    pub fn new(name: &str, parsed: Template, source: &str) -> TRef {
        let lines = line_table(source, 8);
        let mut t = LoadedTemplate {
            name: name.into(),
            parsed: Box::new(parsed),
            macros: Vec::new(),
            enclosing_macro: HashMap::new(),
            lines,
            encoding: None,
            locale: None,
        };
        fn walk(e: &Element, current: Option<&(String, bool)>, t: &mut LoadedTemplate) {
            let mut cur = current.cloned();
            if let ElementKind::Macro { name, function, .. } = &e.kind {
                t.macros.retain(|m| match unsafe { &(**m).kind } {
                    ElementKind::Macro { name: n, .. } => n != name,
                    _ => true,
                });
                t.macros.push(e as *const Element);
                cur = Some((name.clone(), *function));
            }
            if let Some(c) = &current {
                t.enclosing_macro.insert(e as *const Element, (*c).clone());
            }
            for c in &e.children {
                walk(c, cur.as_ref(), t);
            }
            for (_, p) in describe::element_params(e) {
                walk_expr(p, cur.as_ref(), t);
            }
        }
        fn walk_expr(x: &Expr, current: Option<&(String, bool)>, t: &mut LoadedTemplate) {
            if let ExprKind::String { dynamic: Some(parts), .. } = &x.kind {
                for p in parts {
                    if let crate::ast::StringPart::Interpolation(el) = p {
                        walk(el, current, t);
                    }
                }
            }
            for (_, p) in describe::expr_params(x) {
                walk_expr(p, current, t);
            }
        }
        let root: *const Element = &t.parsed.root;
        walk(unsafe { &*root }, None, &mut t);
        Rc::new(t)
    }

    pub fn source_name(&self) -> Option<&str> {
        self.parsed.source_name.as_deref()
    }

    /// `Template.getSource(beginColumn, beginLine, endColumn, endLine)`.
    pub fn get_source(&self, loc: &crate::ast::Loc) -> Option<String> {
        if loc.begin_line < 1 || loc.end_line < 1 {
            return None;
        }
        let (bl, bc, el, ec) = (
            (loc.begin_line - 1) as usize,
            (loc.begin_column - 1) as i64,
            (loc.end_line - 1) as usize,
            (loc.end_column - 1) as i64,
        );
        let mut buf: Vec<u16> = Vec::new();
        for i in bl..=el {
            if let Some(l) = self.lines.get(i) {
                buf.extend_from_slice(l);
            }
        }
        let last_len = self.lines.get(el)?.len() as i64;
        let trailing = last_len - ec - 1;
        if bc < 0 || bc as usize > buf.len() || trailing < 0 || (trailing as usize) > buf.len() - bc as usize {
            return None;
        }
        let end = buf.len() - trailing as usize;
        Some(String::from_utf16_lossy(&buf[bc as usize..end]))
    }

    fn square(&self) -> bool {
        self.parsed.square_bracket_tag_syntax
    }
}

const NOT_FOUND: &str = "freemarker.template.TemplateNotFoundException";

/// `Configuration.getTemplate`'s `TemplateNotFoundException` for a missing template: `name` as asked for,
/// the normalized name when that differs from it (bar a leading `/`), and the reason the cache gave.
fn not_found(cfg: &Configuration, name: &str, missing: &Missing) -> TemplateError {
    let normalized = match &missing.normalized_name {
        Some(n) if name.strip_prefix('/').unwrap_or(name) != n => format!(" (normalized: {})", jquote(n)),
        _ => String::new(),
    };
    let reason = match &missing.reason {
        Some(r) => format!("\nReason given: {}", ensure_sentence_is_closed(r)),
        None => String::new(),
    };
    let backslash = if missing.reason.is_none() && name.contains('\\') {
        "\nWarning: The name contains backslash (\"\\\") instead of slash (\"/\"); template names should use slash \
         only."
    } else {
        ""
    };
    let m = format!(
        "Template not found for name {}{normalized}.{reason}\nThe name was interpreted by this TemplateLoader: {}.{backslash}",
        jquote(name),
        cfg.loader.describe()
    );
    TemplateError { class: NOT_FOUND.into(), message: m.clone(), description: m, position: None }
}

/// `Configuration.ensureSentenceIsClosed`.
fn ensure_sentence_is_closed(s: &str) -> String {
    match s.chars().last() {
        None | Some('.' | '!' | '?') => s.to_string(),
        Some(_) => format!("{s}."),
    }
}

/// `UnsupportedEncodingException` from a reader in a charset the JDK doesn't know.
fn unsupported_encoding(charset: String) -> TemplateError {
    TemplateError {
        class: "java.io.UnsupportedEncodingException".into(),
        message: charset.clone(),
        description: charset,
        position: None,
    }
}

/// `TemplateCache.MaybeMissingTemplate` without a template: the normalized name (`None` when the name was malformed)
/// and why it's missing (`MalformedTemplateNameException.getMessage()` for a malformed name).
#[derive(Debug, Clone, Default)]
pub(crate) struct Missing {
    normalized_name: Option<String>,
    reason: Option<String>,
}

/// What [`Configuration::get_template`] fails with: the exception and its `getTemplateName()`
/// (`TemplateNotFoundException`'s normalized name, `ParseException`'s source name).
#[derive(Debug, Clone)]
pub struct TemplateLoadError {
    pub error: TemplateError,
    pub template_name: Option<String>,
}

/// `TemplateCache.getTemplate(name, locale, customLookupCondition = null, encoding, parseAsFTL)`: the name normalized
/// (`TemplateNameFormat.DEFAULT_2_3_0`; a malformed name is a missing template below incompatible_improvements 2.4.0),
/// looked up (localized, then acquisition), read in `encoding`, and parsed unless `parse` is off (then it's
/// `Template.getPlainTextTemplate`). Cached by name, locale, encoding and `parse`; a template whose `#ftl` header
/// declares another charset is read again in that one (`Template.WrongEncodingException`), and that becomes its
/// encoding.
fn load_template(
    cfg: &Configuration,
    cache: &mut HashMap<String, TRef>,
    name: &str,
    locale: &java_compat::text::Locale,
    encoding: &str,
    parse: bool,
) -> Result<Result<TRef, Missing>, TemplateLoadError> {
    let name = match template_name::normalize_root_based_name(name) {
        Ok(n) => n,
        Err(e) => return Ok(Err(Missing { normalized_name: None, reason: Some(e.message()) })),
    };
    let name = name.as_str();
    let key = cache_key(name, locale, encoding, parse);
    if let Some(t) = cache.get(&key) {
        return Ok(Ok(t.clone()));
    }
    let loader = cfg.loader.as_ref();
    let found = if cfg.localized_lookup {
        lookup_localized(loader, name, locale)
    } else {
        lookup_with_acquisition(loader, name)
    };
    let Some(source_name) = found else {
        return Ok(Err(Missing { normalized_name: Some(name.to_string()), reason: None }));
    };
    let plain = |e: TemplateError| TemplateLoadError { error: e, template_name: None };
    let read = |enc: &str| -> Result<String, TemplateLoadError> {
        match loader.load_in(&source_name, enc) {
            Some(Ok(s)) => Ok(s),
            Some(Err(charset)) => Err(plain(unsupported_encoding(charset))),
            // Gone between findTemplateSource and getReader.
            None => {
                Err(plain(not_found(cfg, name, &Missing { normalized_name: Some(name.to_string()), reason: None })))
            }
        }
    };
    let mut source = read(encoding)?;
    let pc = (cfg.parser_config)(name);
    if !parse {
        let mut parsed = crate::parser::parse("", Some(&source_name), &pc).expect("an empty template parses");
        parsed.root = Element {
            kind: ElementKind::Text { text: source.clone(), unparsed: true },
            loc: Default::default(),
            children: Vec::new(),
        };
        let mut t = LoadedTemplate::new(name, parsed, &source);
        let tm = Rc::get_mut(&mut t).expect("a new template");
        tm.encoding = Some(encoding.to_string());
        tm.locale = Some(locale.clone());
        cache.insert(key, t.clone());
        return Ok(Ok(t));
    }
    let parse_error = |e: crate::error::ParseError| TemplateLoadError {
        template_name: e.template_name.clone(),
        error: TemplateError {
            class: "freemarker.core.ParseException".into(),
            message: e.message(),
            description: e.message(),
            position: Some(Box::new(ErrorPosition {
                template_name: e.template_name.clone(),
                template_source_name: e.template_name.clone(),
                line: e.line,
                column: e.column,
                end_line: e.end_line,
                end_column: e.end_column,
            })),
        },
    };
    let mut actual_encoding = encoding.to_string();
    let parsed = match crate::parser::parse_in_encoding(&source, Some(&source_name), &pc, Some(encoding)) {
        Ok(p) => p,
        Err(TemplateParseError::Parse(e)) => return Err(parse_error(e)),
        Err(TemplateParseError::WrongEncoding(declared)) => {
            source = read(&declared)?;
            actual_encoding = declared;
            match crate::parser::parse_in_encoding(&source, Some(&source_name), &pc, Some(&actual_encoding)) {
                Ok(p) => p,
                Err(TemplateParseError::Parse(e)) => return Err(parse_error(e)),
                // The second read declares yet another charset: the exception TemplateCache doesn't catch again.
                Err(TemplateParseError::WrongEncoding(again)) => {
                    let m = format!(
                        "Encoding specified inside the template ({again}) doesn't match the encoding specified for \
                         the Template constructor ({actual_encoding})."
                    );
                    return Err(plain(TemplateError {
                        class: "freemarker.template.Template$WrongEncodingException".into(),
                        message: m.clone(),
                        description: m,
                        position: None,
                    }));
                }
            }
        }
    };
    let mut t = LoadedTemplate::new(name, parsed, &source);
    let tm = Rc::get_mut(&mut t).expect("a new template");
    tm.encoding = Some(actual_encoding);
    tm.locale = Some(locale.clone());
    cache.insert(key, t.clone());
    Ok(Ok(t))
}

fn cache_key(name: &str, locale: &java_compat::text::Locale, encoding: &str, parse: bool) -> String {
    format!("{name}\0{locale}\0{encoding}\0{parse}")
}

/// `TemplateLookupStrategy.DEFAULT_2_3_0`: `lookupWithLocalizedThenAcquisitionStrategy`, the name with
/// `_` + `Locale.toString()` inserted before its extension, then with the locale's last `_` part dropped, until the
/// bare name.
fn lookup_localized(loader: &dyn TemplateLoader, name: &str, locale: &java_compat::text::Locale) -> Option<String> {
    let (prefix, suffix) = match name.rfind('.') {
        Some(i) => name.split_at(i),
        None => (name, ""),
    };
    let mut locale_name = format!("_{locale}");
    loop {
        let found = lookup_with_acquisition(loader, &format!("{prefix}{locale_name}{suffix}"));
        if found.is_some() {
            return found;
        }
        match locale_name.rfind('_') {
            Some(i) => locale_name.truncate(i),
            None => return None,
        }
    }
}

/// `TemplateCache.lookupTemplateWithAcquisitionStrategy`: a `*` step means "this directory or any parent"; the
/// result is the path the template was found under (its source name).
fn lookup_with_acquisition(loader: &dyn TemplateLoader, path: &str) -> Option<String> {
    if !path.contains('*') {
        return loader.find(path).then(|| path.to_string());
    }
    let mut tokens: Vec<&str> = Vec::new();
    let mut last_asterisk: Option<usize> = None;
    for t in path.split('/').filter(|t| !t.is_empty()) {
        if t == "*" {
            if let Some(i) = last_asterisk {
                tokens.remove(i);
            }
            last_asterisk = Some(tokens.len());
        }
        tokens.push(t);
    }
    let Some(la) = last_asterisk else { return loader.find(path).then(|| path.to_string()) };
    let concat = |from: usize, to: usize| -> String {
        let mut s = String::new();
        for t in &tokens[from..to] {
            s.push_str(t);
            s.push('/');
        }
        s
    };
    let base = concat(0, la);
    let mut resource = concat(la + 1, tokens.len());
    if resource.ends_with('/') {
        resource.pop();
    }
    let mut l = base.len();
    loop {
        let full = format!("{}{}", &base[..l], resource);
        if loader.find(&full) {
            return Some(full);
        }
        if l == 0 {
            return None;
        }
        l = base[..l.saturating_sub(1)].rfind('/').map(|i| i + 1).unwrap_or(0);
    }
}

/// `Environment.Namespace`: a `SimpleHash` bound to the template it belongs to.
pub struct Namespace {
    pub vars: RefCell<IndexMap<String, Model>>,
    pub template: Option<TRef>,
}

impl Namespace {
    fn new(template: Option<TRef>) -> Rc<Namespace> {
        Rc::new(Namespace { vars: RefCell::new(IndexMap::new()), template })
    }
    pub fn get(&self, name: &str) -> Option<Model> {
        self.vars.borrow().get(name).cloned()
    }
    pub fn put(&self, name: &str, value: Model) {
        self.vars.borrow_mut().insert(name.to_string(), value);
    }
    pub fn remove(&self, name: &str) {
        self.vars.borrow_mut().shift_remove(name);
    }
}

impl TemplateModel for Namespace {
    fn class_name(&self) -> &str {
        "freemarker.core.Environment$Namespace"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

impl HashModel for Namespace {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(Namespace::get(self, key))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.vars.borrow().is_empty())
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(self.vars.borrow().keys().map(|k| SimpleScalar::model(k.clone())).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(self.vars.borrow().values().map(|v| Some(v.clone())).collect()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.vars.borrow().len()))
    }
}

/// A `Macro` as a value (`<#macro>`/`<#function>`).
pub struct MacroModel {
    pub elem: *const Element,
    pub template: TRef,
    /// `Macro.WithArgs`: the arguments `?with_args`/`?with_args_last` added.
    pub with_args: Option<Rc<WithArgs>>,
}

/// `Macro.WithArgs`: by name (an extended hash) or by position (a sequence), first or last.
pub struct WithArgs {
    pub by_name: Option<Model>,
    pub by_position: Option<Model>,
    pub order_last: bool,
}

impl MacroModel {
    pub fn element(&self) -> &Element {
        unsafe { &*self.elem }
    }
    pub fn name(&self) -> &str {
        match &self.element().kind {
            ElementKind::Macro { name, .. } => name,
            _ => unreachable!(),
        }
    }
    pub fn is_function(&self) -> bool {
        matches!(self.element().kind, ElementKind::Macro { function: true, .. })
    }
}

impl TemplateModel for MacroModel {
    fn class_name(&self) -> &str {
        "freemarker.core.Macro"
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `IteratorBlock.IterationContext`.
pub(crate) struct IterCtx {
    pub listed: Model,
    pub loop_var: Option<String>,
    pub loop_var2: Option<String>,
    pub visible: Option<String>,
    pub value: Option<Model>,
    pub value2: Option<Model>,
    pub index: usize,
    pub has_next: bool,
    pub hash_listing: bool,
    pub already_entered: bool,
    /// The items of a collection a `#list` without loop variables has started iterating (`openedIterator`): its
    /// `#items` goes on with them instead of asking the collection again (an `Iterator` can be listed only once).
    pub opened: Option<Vec<Option<Model>>>,
}

pub(crate) enum Local {
    Iter(Rc<RefCell<IterCtx>>),
    /// Loop variables of a user-defined directive call, `#nested` parameters.
    Vars(Rc<RefCell<Vec<(String, Option<Model>)>>>),
    /// A lambda argument (`LocalContextWithNewLocal`): a null argument is `TemplateNullModel`, which hides the
    /// variables of the same name further out.
    Lambda(Rc<(String, Option<Model>)>),
}

/// The positional arguments of a macro or function call: expressions evaluated in the caller's context, or values.
pub(crate) enum Positional<'a> {
    Exprs(&'a [Expr]),
    Values(Vec<Option<Model>>),
}

impl Positional<'_> {
    fn len(&self) -> usize {
        match self {
            Positional::Exprs(a) => a.len(),
            Positional::Values(v) => v.len(),
        }
    }
}

/// `Macro.Context`.
pub(crate) struct MacroCtx {
    pub locals: RefCell<IndexMap<String, Option<Model>>>,
    /// The `<@...>` element (with its template), whose children are the nested content.
    pub call_place: Option<(*const Element, TRef)>,
    /// `callPlace.getTemplate()`: the template of the `<@...>` element or the function call expression.
    pub caller_template: TRef,
    pub nested_ns: Rc<Namespace>,
    pub nested_params: Option<Vec<String>>,
    pub prev_locals: RefCell<Vec<Local>>,
    pub prev_ctx: Option<Rc<MacroCtx>>,
    /// `.args`, when the macro uses it (`argsSpecialVariableValue`).
    pub args: RefCell<Option<Model>>,
}

#[derive(Clone)]
struct Frame {
    e: *const Element,
    t: TRef,
    in_assignment_instruction: bool,
    /// A macro or function called with `?with_args` arguments (`Macro.dump` adds `?with_args(...)`).
    with_args: bool,
}

/// `Environment`: the state of one `Template.process` call.
pub struct Environment<'c> {
    pub cfg: &'c Configuration,
    root: Model,
    main_template: TRef,
    global_ns: Rc<Namespace>,
    main_ns: Rc<Namespace>,
    current_ns: Rc<Namespace>,
    loaded_libs: HashMap<String, Rc<Namespace>>,
    macro_ns: HashMap<*const Element, Rc<Namespace>>,
    pub(crate) outs: Vec<String>,
    stack: Vec<Frame>,
    pub(crate) locals: Vec<Local>,
    pub(crate) macro_ctx: Option<Rc<MacroCtx>>,
    pub(crate) last_return: Option<Model>,
    in_attempt: bool,
    cache: HashMap<String, TRef>,
    /// The template the expressions being evaluated belong to.
    pub(crate) expr_template: TRef,
    /// `number_format` / `boolean_format` as `#setting` left them.
    pub(crate) number_format: String,
    pub(crate) boolean_format: String,
    /// `c_format` as `#setting` left it.
    pub(crate) c_format: numfmt::CFormat,
    /// `cachedTemplateNumberFormat` when the `number_format` is `c`: the `c_format` it was resolved with, kept until
    /// the `number_format` is set again (`setCFormat` doesn't drop it).
    pub(crate) default_c: Rc<std::cell::Cell<Option<numfmt::CFormat>>>,
    /// `classic_compatible` as `#setting` left it (`getClassicCompatibleAsInt()`: 0, 1 or 2).
    pub(crate) classic: u8,
    /// `locale` as `#setting` left it.
    pub(crate) locale: java_compat::text::Locale,
    /// `output_encoding` and `url_escaping_charset` as `#setting` left them, shared with `?url` results.
    pub(crate) encodings: url::SharedEncodings,
    /// The date/time settings and formats, shared with the lazy results of the date built-ins.
    pub(crate) dates: dates::Dates,
    /// `getTemplate()` below incompatible_improvements 2.3.22 (and `getTemplate230()`): the template being included
    /// (`#include`, `#import`, `?interpret`), else the main template.
    pub(crate) include_parent: TRef,
    /// The expressions `?eval` parsed, kept while models and errors may point into them.
    pub(crate) eval_exprs: Vec<Box<Expr>>,
    /// `recoveredErrorStack`: the messages of the errors `#recover` blocks handle.
    recovered_errors: Vec<String>,
    /// The counting limits of the `?size` expressions being compared with an integer literal.
    pub(crate) size_limits: Vec<(*const Expr, usize)>,
}

impl<'c> Environment<'c> {
    pub fn new(cfg: &'c Configuration, template: TRef, root: Model) -> Environment<'c> {
        let main_ns = Namespace::new(Some(template.clone()));
        let mut env = Environment {
            cfg,
            root,
            main_template: template.clone(),
            global_ns: Namespace::new(None),
            main_ns: main_ns.clone(),
            current_ns: main_ns,
            loaded_libs: HashMap::new(),
            macro_ns: HashMap::new(),
            outs: vec![String::new()],
            stack: Vec::new(),
            locals: Vec::new(),
            macro_ctx: None,
            last_return: None,
            in_attempt: false,
            cache: HashMap::new(),
            expr_template: template.clone(),
            number_format: cfg.number_format.clone(),
            boolean_format: cfg.boolean_format.clone(),
            c_format: cfg.c_format.unwrap_or_else(|| numfmt::CFormat::default_for(cfg.incompatible_improvements)),
            default_c: Rc::new(std::cell::Cell::new(None)),
            classic: cfg.classic_compatible,
            locale: cfg.locale.clone(),
            encodings: Rc::new(std::cell::RefCell::new(url::Encodings {
                output_encoding: cfg.output_encoding.clone(),
                url_escaping_charset: cfg.url_escaping_charset.clone(),
            })),
            dates: Rc::new(std::cell::RefCell::new(dates::DateState::new(
                cfg.time_zone.clone(),
                cfg.sql_date_and_time_time_zone.clone(),
                cfg.date_format.clone(),
                cfg.time_format.clone(),
                cfg.datetime_format.clone(),
            ))),
            eval_exprs: Vec::new(),
            include_parent: template.clone(),
            recovered_errors: Vec::new(),
            size_limits: Vec::new(),
        };
        env.dates.borrow_mut().locale = cfg.locale.clone();
        env.dates.borrow_mut().incompatible_improvements = cfg.incompatible_improvements;
        env.import_macros(&template);
        env
    }

    /// `process()`: the output, or the exception.
    pub fn process(&mut self) -> Result<String, TemplateError> {
        let t = self.main_template.clone();
        let r = (|| -> R<()> {
            for (ns, name) in self.cfg.auto_imports.clone() {
                self.import_lib(&name, Some(&ns), None)?;
            }
            for name in self.cfg.auto_includes.clone() {
                let it = match self.get_template(&name, None, true) {
                    Ok(it) => it,
                    Err(e) => return Err(self.template_loading_error("inclusion", None, e)),
                };
                self.include_template(&it)?;
            }
            let root: *const Element = &t.parsed.root;
            self.visit(unsafe { &*root }, &t)
        })();
        match r {
            Ok(()) | Err(Flow::Stop) => Ok(std::mem::take(&mut self.outs[0])),
            Err(Flow::Error(e)) => Err(*e),
            Err(Flow::Break) | Err(Flow::Continue) | Err(Flow::Return) => Ok(std::mem::take(&mut self.outs[0])),
        }
    }

    pub(crate) fn write(&mut self, s: &str) {
        self.outs.last_mut().unwrap().push_str(s);
    }

    // ---- Errors ----

    fn stack_entries(&self) -> Vec<StackEntry> {
        let n = self.stack.len();
        let mut out = Vec::new();
        for (i, f) in self.stack.iter().enumerate().rev() {
            let e = unsafe { &*f.e };
            let shown = i == n - 1 || is_shown_in_stack_trace(e);
            if !shown {
                continue;
            }
            let is_root = std::ptr::eq(f.e, &f.t.parsed.root);
            let mac =
                f.t.enclosing_macro
                    .get(&f.e)
                    .or_else(|| if matches!(e.kind, ElementKind::Macro { .. }) { None } else { None });
            let mac = match (&e.kind, mac) {
                (ElementKind::Macro { name, function, .. }, _) => Some((name.as_str(), *function)),
                (_, Some((n, fun))) => Some((n.as_str(), *fun)),
                _ => None,
            };
            out.push(StackEntry {
                description: match &e.kind {
                    ElementKind::Transform { exp, .. } => describe::transform_description(e, f.t.get_source(&exp.loc)),
                    ElementKind::Macro { function, .. } if f.with_args => {
                        let d = describe::element_description_ctx(e, f.in_assignment_instruction, is_root);
                        let sym = if *function { "#function" } else { "#macro" };
                        let bi = if f.t.parsed.naming_convention == crate::lexer::NamingConvention::CamelCase {
                            "withArgs"
                        } else {
                            "with_args"
                        };
                        format!("{sym}?{bi}(...){}", &d[sym.len()..])
                    }
                    _ => describe::element_description_ctx(e, f.in_assignment_instruction, is_root),
                },
                location: error::location(f.t.source_name(), mac, e.loc.begin_line, e.loc.begin_column),
                is_body_instruction: matches!(e.kind, ElementKind::Nested(_)),
                shown,
            });
        }
        out
    }

    /// Creates the exception `class` with `desc`, against the current instruction stack.
    pub(crate) fn error(&self, class: &str, desc: Desc) -> Flow {
        let top = self.stack.last().map(|f| unsafe { &*f.e });
        let square = self.stack.last().map(|f| f.t.square()).unwrap_or(false);
        let text = desc.render(top, square);
        let mut e = error::build(class, text, &self.stack_entries());
        e.position = self.error_position(&desc).map(Box::new);
        Flow::Error(Box::new(e))
    }

    /// `TemplateException.calculatePosition`: the blamed expression's position, or else the failing instruction's;
    /// none for a line below 1 (an `?eval`-ed expression). An expression blamed after it was evaluated
    /// ([`Desc::blame_detached`]) falls back to the instruction.
    fn error_position(&self, desc: &Desc) -> Option<ErrorPosition> {
        let (loc, t) = match (desc.blamed, self.stack.last()) {
            (Some(x), _) => (&x.loc, &self.expr_template),
            (None, Some(f)) => (unsafe { &(*f.e).loc }, &f.t),
            (None, None) => return None,
        };
        if loc.begin_line <= 0 {
            return None;
        }
        Some(ErrorPosition {
            template_name: Some(t.name.clone()).filter(|n| !n.is_empty()),
            template_source_name: t.source_name().map(str::to_string),
            line: loc.begin_line,
            column: loc.begin_column,
            end_line: loc.end_line,
            end_column: loc.end_column,
        })
    }

    pub(crate) fn misc_error(&self, desc: Desc) -> Flow {
        self.error("freemarker.core._MiscTemplateException", desc)
    }

    /// The location of an expression of the template being evaluated (`getStartLocation()`).
    pub(crate) fn expr_location(&self, e: &Expr) -> (String, String) {
        let loc = error::location(self.expr_template.source_name(), None, e.loc.begin_line, e.loc.begin_column);
        let text = self.expr_template.get_source(&e.loc).unwrap_or_else(|| e.canonical_form());
        (loc, text)
    }

    /// `InvalidReferenceException.getInstance(blamed, env)`.
    pub(crate) fn invalid_reference(&self, blamed: &Expr) -> Flow {
        const TIP: [&str; 7] = [
            "If the failing expression is known to legally refer to something that's sometimes null or missing, \
             either specify a default value like myOptionalVar!myDefault, or use ",
            "<#if myOptionalVar??>",
            "when-present",
            "<#else>",
            "when-missing",
            "</#if>",
            ". (These only cover the last step of the expression; to cover the whole expression, use parenthesis: \
             (myOptionalVar.foo)!myDefault, (myOptionalVar.foo)??",
        ];
        let tip = || Tip::Parts(TIP.iter().map(|s| s.to_string()).collect());
        let mut d =
            Desc::new("The following has evaluated to null or missing:").blame(blamed, self.expr_location(blamed));
        let ends_with_dollar = match &blamed.kind {
            ExprKind::Identifier(n) => n.starts_with('$'),
            ExprKind::Dot { key, .. } => key.starts_with('$'),
            _ => false,
        };
        if ends_with_dollar {
            d = d.tip("Variable references must not start with \"$\", unless the \"$\" is really part of the variable name.")
                .tip(tip());
        } else if let ExprKind::Dot { key, .. } = &blamed.kind {
            d = d.tip("It's the step after the last dot that caused this error, not those before it.");
            if key == "size" {
                d = d.tip("To query the size of a collection or map use ?size, like myList?size");
            } else if key == "length" {
                d = d.tip("To query the length of a string use ?length, like myString?size");
            }
            d = d.tip(tip());
        } else if let ExprKind::DynamicKey { .. } = &blamed.kind {
            d = d.tip("It's the final [] step that caused this error, not those before it.").tip(tip());
        } else if matches!(&blamed.kind, ExprKind::Identifier(n) if n == "JspTaglibs") {
            d = d
                .tip(
                    "The \"JspTaglibs\" variable isn't a core FreeMarker feature; it's only available when templates \
                     are invoked through freemarker.ext.servlet.FreemarkerServlet (or other custom FreeMarker-JSP \
                     integration solution).",
                )
                .tip(tip());
        } else {
            d = d.tip(tip());
        }
        self.error("freemarker.core.InvalidReferenceException", d)
    }

    /// `UnexpectedTypeException` subclasses: "Expected a(n) `expected`, but this has evaluated to ...".
    pub(crate) fn unexpected_type(
        &self,
        class: &str,
        blamed: &Expr,
        model: Option<&Model>,
        expected: &str,
        tips: Vec<Tip>,
    ) -> Flow {
        let Some(model) = model else { return self.invalid_reference(blamed) };
        let mut d = Desc::parts(vec![
            "Expected ".into(),
            a_or_an(expected),
            ", but this has evaluated to ".into(),
            a_or_an(&ftl_type_description(Some(model.as_ref()))),
            ":".into(),
        ])
        .blame(blamed, self.expr_location(blamed))
        .show_blamer();
        if let Some(t) = model.explain_type_error() {
            d = d.tip(t);
        }
        for t in tips {
            d = d.tip(t);
        }
        if model.as_collection().is_some() && (expected.contains("sequence") || expected == "extended collection") {
            d = d.tip(
                "As the problematic value contains a collection of items, you could convert it to a sequence like \
                 someValue?sequence. Be sure though that you won't have a large number of items, as all will be \
                 held in memory the same time.",
            );
        }
        self.error(class, d)
    }

    /// A `TemplateModelException` thrown by a model, as the engine reports it.
    pub(crate) fn model_error(&self, e: ModelError) -> Flow {
        if e.is_unchecked() {
            return TemplateError {
                class: e.class.into(),
                message: e.message.clone(),
                description: e.message,
                position: None,
            }
            .into();
        }
        // A message that embeds another exception's `getMessage()` gets that exception's FTL stack trace here (it
        // was thrown with the same instruction stack).
        let message = if e.message.contains(error::NESTED_STACK_TRACE) {
            let stack = error::build("", String::new(), &self.stack_entries()).message;
            e.message.replace(error::NESTED_STACK_TRACE, &stack)
        } else {
            e.message
        };
        self.error(e.class, Desc::new(message))
    }

    // ---- Variables ----

    fn local_lookup(&self, name: &str) -> Option<Option<Model>> {
        local_lookup(&self.locals, self.macro_ctx.as_ref(), name, self.cfg.fallback_on_null_loop_variable)
    }

    /// `getLocalVariable`.
    pub fn get_local_variable(&self, name: &str) -> Option<Model> {
        self.local_lookup(name).flatten()
    }

    /// `getVariable(name)`.
    pub fn get_variable(&self, name: &str) -> R<Option<Model>> {
        if let Some(v) = self.local_lookup(name) {
            return Ok(v);
        }
        if let Some(v) = self.current_ns.get(name) {
            return Ok(Some(v));
        }
        self.get_global_variable(name)
    }

    /// `getGlobalVariable(name)`.
    pub fn get_global_variable(&self, name: &str) -> R<Option<Model>> {
        if let Some(v) = self.global_ns.get(name) {
            return Ok(Some(v));
        }
        self.get_data_model_or_shared_variable(name)
    }

    pub fn get_data_model_or_shared_variable(&self, name: &str) -> R<Option<Model>> {
        let h = self.root.as_hash().expect("data model is a hash");
        if let Some(v) = h.get(name).map_err(|e| self.model_error(e))? {
            return Ok(Some(v));
        }
        Ok(self.cfg.shared.get(name).cloned())
    }

    pub fn current_namespace(&self) -> Rc<Namespace> {
        self.current_ns.clone()
    }

    pub fn main_namespace(&self) -> Rc<Namespace> {
        self.main_ns.clone()
    }

    pub fn global_namespace(&self) -> Rc<Namespace> {
        self.global_ns.clone()
    }

    pub fn data_model(&self) -> Model {
        self.root.clone()
    }

    /// `applyEqualsOperatorLenient`: `==` where values of different types are just not equal.
    pub fn apply_equals_operator_lenient(&self, a: &Model, b: &Model) -> R<bool> {
        let dummy = Expr { kind: ExprKind::Boolean(true), loc: Default::default() };
        self.compare(Some(a), None, eval::CmpOp::Eq, None, Some(b), None, &dummy, false, true)
    }

    pub(crate) fn macro_namespace(&self, m: &MacroModel) -> Option<Rc<Namespace>> {
        self.macro_ns.get(&m.elem).cloned()
    }

    pub(crate) fn current_template(&self) -> TRef {
        self.stack.last().map(|f| f.t.clone()).unwrap_or_else(|| self.main_template.clone())
    }

    pub(crate) fn main_template(&self) -> TRef {
        self.main_template.clone()
    }

    // ---- Visiting ----

    fn push(&mut self, e: &Element, t: &TRef, in_ai: bool) {
        self.stack.push(Frame {
            e: e as *const Element,
            t: t.clone(),
            in_assignment_instruction: in_ai,
            with_args: false,
        });
    }

    pub(crate) fn visit(&mut self, e: &Element, t: &TRef) -> R<()> {
        self.visit_ctx(e, t, false)
    }

    fn visit_ctx(&mut self, e: &Element, t: &TRef, in_ai: bool) -> R<()> {
        self.push(e, t, in_ai);
        let prev_t = std::mem::replace(&mut self.expr_template, t.clone());
        let r = self.accept(e, t);
        self.expr_template = prev_t;
        self.stack.pop();
        r
    }

    pub(crate) fn visit_children(&mut self, e: &Element, t: &TRef) -> R<()> {
        for c in &e.children {
            self.visit(c, t)?;
        }
        Ok(())
    }

    fn accept(&mut self, e: &Element, t: &TRef) -> R<()> {
        use ElementKind::*;
        match &e.kind {
            Text { text, .. } => {
                self.write(text);
                Ok(())
            }
            MixedContent => self.visit_children(e, t),
            Interpolation { exp, escaped, output_format, auto_escape, .. } => {
                let x = if escaped.loc == exp.loc { exp } else { escaped };
                self.interpolate(x, output_format, *auto_escape)
            }
            NumericalInterpolation { exp, format, auto_escape_format } => {
                self.numerical_interpolation(exp, *format, auto_escape_format.as_ref())
            }
            If => {
                // IfBlock.accept: the stack top becomes each ConditionalBlock in turn (replaceElementStackTop).
                for c in &e.children {
                    if let Conditional { condition, .. } = &c.kind {
                        self.stack.last_mut().unwrap().e = c as *const Element;
                        let ok = match condition {
                            None => true,
                            Some(cond) => self.eval_to_boolean(cond)?,
                        };
                        if ok {
                            return self.visit_children(c, t);
                        }
                    }
                }
                Ok(())
            }
            Conditional { condition, .. } => {
                if let Some(cond) = condition {
                    if !self.eval_to_boolean(cond)? {
                        return Ok(());
                    }
                }
                self.visit_children(e, t)
            }
            List { .. } => self.list(e, t).map(|_| ()),
            ListElseContainer => {
                let list = &e.children[0];
                self.push(list, t, false);
                let r = self.list(list, t);
                self.stack.pop();
                if !r? {
                    self.visit(&e.children[1], t)?;
                }
                Ok(())
            }
            ElseOfList => self.visit_children(e, t),
            Items { loop_var, loop_var2 } => self.items(e, t, loop_var, loop_var2.as_deref()),
            Sep => {
                let ctx = self.closest_iteration();
                match ctx {
                    None => Err(self.misc_error(Desc::new(format!(
                        "#{} must be inside a #list (or #foreach) or #items block.",
                        "sep"
                    )))),
                    Some(c) => {
                        if c.borrow().has_next {
                            self.visit_children(e, t)
                        } else {
                            Ok(())
                        }
                    }
                }
            }
            Break => Err(Flow::Break),
            Continue => Err(Flow::Continue),
            Return(exp) => {
                if let Some(x) = exp {
                    let v = self.eval(x)?;
                    self.last_return = v;
                }
                Err(Flow::Return)
            }
            Stop(exp) => match exp {
                None => Err(self.error("freemarker.core.StopException", Desc::new(""))),
                Some(x) => {
                    let s = self.eval_to_plain_text(x)?;
                    Err(self.error("freemarker.core.StopException", Desc::new(s)))
                }
            },
            Flush | Trim { .. } | Comment(_) | Setting { .. } => {
                if let Setting { key, value } = &e.kind {
                    self.setting(key, value)?;
                }
                Ok(())
            }
            Assignment { .. } => self.assignment(e, None),
            AssignmentInstruction { namespace, .. } => {
                let ns = match namespace {
                    Some(n) => Some(self.eval_namespace(n)?),
                    None => None,
                };
                for c in &e.children {
                    self.push(c, t, true);
                    let r = self.assignment(c, ns.clone());
                    self.stack.pop();
                    r?;
                }
                Ok(())
            }
            BlockAssignment { var_name, scope, namespace, markup_output_format } => {
                let ns = match namespace {
                    Some(n) => Some(self.eval_namespace(n)?),
                    None => None,
                };
                self.outs.push(String::new());
                let r = self.visit_children(e, t);
                let s = self.outs.pop().unwrap();
                r?;
                let value: Model = match markup_output_format {
                    Some(f) => Rc::new(MarkupOutput::from_markup(f.clone(), s)),
                    None => SimpleScalar::model(s),
                };
                self.set_scoped(*scope, var_name, value, ns)
            }
            Macro { .. } => {
                self.visit_macro_def(e, t);
                Ok(())
            }
            UnifiedCall { .. } => self.unified_call(e, t),
            Nested(params) => self.nested(params.as_deref()),
            Import { name, namespace } => {
                let n = self.eval_to_plain_text(name)?;
                let full = self.to_full_template_name(&t.name, &n);
                self.import_lib(&full, Some(namespace), Some((name, &n)))?;
                Ok(())
            }
            Include { name, encoding, ignore_missing, parse } => {
                let n = self.eval_to_plain_text(name)?;
                let full = self.to_full_template_name(&t.name, &n);
                let encoding = match encoding {
                    Some(x) => Some(self.eval_to_plain_text(x)?),
                    None => None,
                };
                let parse_ftl = match parse {
                    Some(x) => {
                        let v = self.eval(x)?;
                        match &v {
                            Some(m) if m.as_scalar().is_some() => {
                                let s = m.as_scalar().unwrap().get_as_string().map_err(|e| self.model_error(e))?;
                                match get_yes_no(s.as_deref().unwrap_or("")) {
                                    Some(b) => b,
                                    None => {
                                        return Err(self.misc_error(Desc::parts(vec![
                                            "Value must be boolean (or one of these strings: \"n\", \"no\", \"f\", \"false\", \"y\", \"yes\", \"t\", \"true\"), but it was ".into(),
                                            jquote(s.as_deref().unwrap_or("")),
                                            ".".into(),
                                        ]).blame(x, self.expr_location(x))));
                                    }
                                }
                            }
                            Some(m) if m.as_boolean().is_some() => {
                                m.as_boolean().unwrap().get_as_boolean().map_err(|e| self.model_error(e))?
                            }
                            _ => {
                                return Err(self.unexpected_type(
                                    "freemarker.core.NonBooleanException",
                                    x,
                                    v.as_ref(),
                                    "boolean",
                                    vec![],
                                ));
                            }
                        }
                    }
                    None => true,
                };
                let ignore = match ignore_missing {
                    Some(x) => self.eval_to_boolean(x)?,
                    None => false,
                };
                self.include(&full, encoding.as_deref(), ignore, parse_ftl, name, &n)
            }
            Compress => {
                self.outs.push(String::new());
                let r = self.visit_children(e, t);
                let s = self.outs.pop().unwrap();
                r?;
                self.write(&standard_compress(&s));
                Ok(())
            }
            Switch { exp, first_case_index } => self.switch(e, t, exp, *first_case_index),
            Case { .. } => self.visit_children(e, t),
            OutputFormatBlock { .. } | AutoEsc | NoAutoEsc | Escape { .. } | NoEscape => self.visit_children(e, t),
            Attempt => {
                let attempted = &e.children[0];
                let recover = &e.children[1];
                let saved_outs = self.outs.len();
                self.outs.push(String::new());
                let prev = self.in_attempt;
                self.in_attempt = true;
                let saved_stack = self.stack.len();
                let r = self.visit(attempted, t);
                self.in_attempt = prev;
                self.stack.truncate(saved_stack);
                match r {
                    Ok(()) => {
                        let s = self.outs.pop().unwrap();
                        self.outs.truncate(saved_outs);
                        self.write(&s);
                        Ok(())
                    }
                    Err(Flow::Error(err)) if !err.is_unchecked() => {
                        self.outs.truncate(saved_outs);
                        self.recovered_errors.push(err.message.clone());
                        let r = self.visit(recover, t);
                        self.recovered_errors.pop();
                        r
                    }
                    Err(other) => {
                        let s = self.outs.pop().unwrap();
                        self.outs.truncate(saved_outs);
                        self.write(&s);
                        Err(other)
                    }
                }
            }
            Recover => self.visit_children(e, t),
            Transform { exp, args, .. } => {
                // TransformBlock.accept: Environment.getTransform, then the arguments.
                let v = self.eval(exp)?;
                let v = match v {
                    Some(m) if m.as_transform().is_some() => Some(m),
                    _ => match &exp.kind {
                        ExprKind::Identifier(n) => {
                            self.cfg.shared.get(n).filter(|m| m.as_transform().is_some()).cloned()
                        }
                        _ => None,
                    },
                };
                let Some(tm) = v else {
                    let v = self.eval(exp)?;
                    return Err(self.unexpected_type(
                        "freemarker.core.UnexpectedTypeException",
                        exp,
                        v.as_ref(),
                        "transform",
                        vec![],
                    ));
                };
                let mut params = Vec::new();
                if let Some(args) = args {
                    for (k, v) in java_hash_map_order(args) {
                        let val = self.eval(v)?;
                        params.push((k.clone(), val));
                    }
                }
                let body = if e.children.is_empty() { None } else { Some((e as *const Element, t.clone())) };
                let mut call = DirectiveCall { env: self, params, loop_vars: Vec::new(), body, body_params: None };
                tm.as_transform().unwrap().transform(&mut call)
            }
            // `VisitNode.accept`: the target must be a node. Keycloak puts no node in a data model and no template
            // construct makes one, so only the failures are reachable; a host's own node is not visited.
            Visit { node, .. } => {
                let v = self.eval(node)?;
                match &v {
                    Some(m) if m.as_node().is_some() => Err(self.misc_error(Desc::new(format!(
                        "{} is not supported by freemarker-rs yet.",
                        describe::element_symbol(e)
                    )))),
                    _ => {
                        Err(self.unexpected_type("freemarker.core.NonNodeException", node, v.as_ref(), "node", vec![]))
                    }
                }
            }
            // `RecurseNode.accept`: the target (else the current visitor node, which is always null here) must be a
            // node; the namespaces are evaluated (libraries imported) before that is checked.
            Recurse { node, namespaces } => {
                let v = match node {
                    Some(x) => self.eval(x)?,
                    None => None,
                };
                if let (Some(x), Some(m)) = (node, &v)
                    && m.as_node().is_none()
                {
                    // `new NonNodeException(targetNode, node, "node", env)`: "node" is the tip.
                    return Err(self.unexpected_type(
                        "freemarker.core.NonNodeException",
                        x,
                        v.as_ref(),
                        "node",
                        vec![Tip::from("node")],
                    ));
                }
                if let Some(ns) = namespaces {
                    self.recurse_namespaces(ns)?;
                }
                if v.is_some() {
                    return Err(self.misc_error(Desc::new(format!(
                        "{} is not supported by freemarker-rs yet.",
                        describe::element_symbol(e)
                    ))));
                }
                Err(self.error(
                    "freemarker.core._TemplateModelException",
                    Desc::new("The target node of recursion is missing or null."),
                ))
            }
            // `Environment.fallback()` outside a visit: `getNodeProcessor` reads the null `nodeNamespaces`.
            Fallback => Err(TemplateError {
                class: "java.lang.NullPointerException".into(),
                message: "Cannot invoke \"freemarker.template.TemplateSequenceModel.size()\" because \
                          \"this.nodeNamespaces\" is null"
                    .into(),
                description: String::new(),
                position: None,
            }
            .into()),
        }
    }

    /// The `using` clause of `#recurse`: a string literal imports that library (its loading failure propagates
    /// as it is), a list literal imports each string literal item (`ListLiteral.evaluateStringsToNamespaces`), and
    /// anything else must be a hash or a sequence.
    fn recurse_namespaces(&mut self, ns: &Expr) -> R<()> {
        let v = self.eval(ns)?;
        match &ns.kind {
            ExprKind::String { .. } => {
                let name = v.as_ref().and_then(|m| m.as_scalar()).and_then(|s| s.get_as_string().ok().flatten());
                let name = name.unwrap_or_default();
                if let Err(err) = self.get_template(&name, None, true) {
                    return Err(err.into());
                }
                self.import_lib(&name, None, None)?;
            }
            ExprKind::List(items) => {
                for item in items {
                    if let ExprKind::String { value, .. } = &item.kind {
                        if let Err(err) = self.get_template(value, None, true) {
                            return Err(self.misc_error(
                                Desc::parts(vec![
                                    "Couldn't import library ".into(),
                                    jquote(value),
                                    ": ".into(),
                                    err.message.into(),
                                ])
                                .blame(item, self.expr_location(item)),
                            ));
                        }
                        self.import_lib(value, None, None)?;
                    }
                }
            }
            _ => {
                let ok = v.as_ref().is_some_and(|m| m.as_hash().is_some() || m.as_sequence().is_some());
                if !ok {
                    return Err(self.unexpected_type(
                        "freemarker.core.NonSequenceException",
                        ns,
                        v.as_ref(),
                        "sequence",
                        vec![],
                    ));
                }
            }
        }
        Ok(())
    }

    // ---- Output ----

    /// `DollarVariable.accept`.
    fn interpolate(&mut self, x: &Expr, output_format: &OutputFormat, auto_escape: bool) -> R<()> {
        let v = self.eval(x)?;
        match self.coerce_to_string_or_markup(v.as_ref(), x, "${...}")? {
            StringOrMarkup::Str(s) => {
                if auto_escape {
                    let esc = escape(output_format, &s);
                    self.write(&esc);
                } else {
                    self.write(&s);
                }
            }
            StringOrMarkup::Markup(m) => {
                let mf = &m.format;
                if mf != output_format && *output_format != OutputFormat::Undefined {
                    let plain = match &m.plain {
                        Some(p) => p.clone(),
                        None => {
                            return Err(self.error(
                                "freemarker.template.TemplateModelException",
                                Desc::parts(vec![
                                    "The value to print is in ".into(),
                                    mf.to_string(),
                                    " format, which differs from the current output format, ".into(),
                                    output_format.to_string(),
                                    ". Format conversion wasn't possible.".into(),
                                ])
                                .blame(x, self.expr_location(x)),
                            ));
                        }
                    };
                    if output_format.is_markup() {
                        let esc = escape(output_format, &plain);
                        self.write(&esc);
                    } else {
                        self.write(&plain);
                    }
                } else {
                    let s = m.markup();
                    self.write(&s);
                }
            }
        }
        Ok(())
    }

    /// `NumericalOutput.accept` (`#{...}`).
    fn numerical_interpolation(
        &mut self,
        x: &Expr,
        format: Option<(i32, i32)>,
        auto_escape_format: Option<&OutputFormat>,
    ) -> R<()> {
        let n = self.eval_to_number(x)?;
        let s = match format {
            None => numfmt::numerical(&n, 0, 50, &self.locale),
            Some((min, max)) => numfmt::numerical(&n, min, max, &self.locale),
        };
        match auto_escape_format {
            Some(f) => {
                let esc = escape(f, &s);
                self.write(&esc)
            }
            None => self.write(&s),
        }
        Ok(())
    }

    // ---- #list ----

    fn closest_iteration(&self) -> Option<Rc<RefCell<IterCtx>>> {
        for l in self.locals.iter().rev() {
            if let Local::Iter(c) = l {
                return Some(c.clone());
            }
        }
        None
    }

    /// `IteratorBlock.acceptWithResult`; `true` if the listed value had items.
    fn list(&mut self, e: &Element, t: &TRef) -> R<bool> {
        let ElementKind::List { exp, loop_var, loop_var2, hash_listing, .. } = &e.kind else { unreachable!() };
        // The listed expression may give a lazily generated result (`listedExp.enableLazilyGeneratedResult()`).
        let listed = match self.eval_listable(exp)? {
            streams::Listable::Value(Some(v)) => v,
            // Classic-compatible mode lists null as an empty sequence.
            streams::Listable::Value(None) if self.classic != 0 => return Ok(false),
            streams::Listable::Value(None) => return Err(self.invalid_reference(exp)),
            streams::Listable::Lazy(mut l) if loop_var.is_some() && !*hash_listing => {
                return self.list_lazy(e, t, &mut l, loop_var.clone());
            }
            streams::Listable::Lazy(mut l) => self.lazy_to_model(&mut l)?,
        };
        let ctx = Rc::new(RefCell::new(IterCtx {
            listed,
            loop_var: loop_var.clone(),
            loop_var2: loop_var2.clone(),
            visible: None,
            value: None,
            value2: None,
            index: 0,
            has_next: false,
            hash_listing: *hash_listing,
            already_entered: false,
            opened: None,
        }));
        self.locals.push(Local::Iter(ctx.clone()));
        let r = self.iterate(&ctx, e, t, Some(exp));
        self.locals.pop();
        r
    }

    /// `#list` with a loop variable over a lazily generated result: `hasNext()`, then per element `next()`,
    /// `hasNext()` (so a filter looks for the following element before the body runs) and the body.
    fn list_lazy(&mut self, e: &Element, t: &TRef, l: &mut streams::Lazy, loop_var: Option<String>) -> R<bool> {
        if !self.lazy_has_next(l)? {
            return Ok(false);
        }
        let ctx = Rc::new(RefCell::new(IterCtx {
            listed: Rc::new(SimpleSequence {
                items: RefCell::new(Vec::new()),
                class: "freemarker.core.LazilyGeneratedCollectionModel",
            }),
            loop_var,
            loop_var2: None,
            visible: None,
            value: None,
            value2: None,
            index: 0,
            has_next: false,
            hash_listing: false,
            already_entered: false,
            opened: None,
        }));
        self.locals.push(Local::Iter(ctx.clone()));
        let r = (|| -> R<bool> {
            let mut i = 0;
            loop {
                let item = self.lazy_next(l)?.flatten();
                let has_next = self.lazy_has_next(l)?;
                {
                    let mut c = ctx.borrow_mut();
                    c.value = item;
                    c.has_next = has_next;
                    c.visible = c.loop_var.clone();
                    c.index = i;
                }
                let r = self.visit_children(e, t);
                ctx.borrow_mut().visible = None;
                match r {
                    Ok(()) | Err(Flow::Continue) => {}
                    Err(Flow::Break) => break,
                    Err(er) => return Err(er),
                }
                if !has_next {
                    break;
                }
                i += 1;
            }
            Ok(true)
        })();
        self.locals.pop();
        r
    }

    /// `executeNestedContent` for the listing `ctx`, running `body`'s children per item.
    fn iterate(&mut self, ctx: &Rc<RefCell<IterCtx>>, body: &Element, t: &TRef, list_exp: Option<&Expr>) -> R<bool> {
        let (listed, hash_listing, has_var) = {
            let c = ctx.borrow();
            (c.listed.clone(), c.hash_listing, c.loop_var.is_some())
        };
        if !hash_listing {
            let items: Vec<Option<Model>>;
            if let Some(coll) = listed.as_collection() {
                let opened = ctx.borrow_mut().opened.take();
                items = match opened {
                    Some(v) => v,
                    None => coll.items().map_err(|e| self.model_error(e))?,
                };
            } else if let Some(seq) = listed.as_sequence() {
                // `size()` once, then `get(index)` as each item is reached, so a `#break` stops the fetching (an
                // endless `ListableRightUnboundedRangeModel` can be listed up to a `#break`).
                let n = seq.size().map_err(|e| self.model_error(e))?;
                if n == 0 {
                    return Ok(false);
                }
                if !has_var {
                    self.visit_children(body, t)?;
                    return Ok(true);
                }
                for i in 0..n {
                    let item = listed.as_sequence().unwrap().get(i).map_err(|e| self.model_error(e))?;
                    {
                        let mut c = ctx.borrow_mut();
                        c.value = item;
                        c.has_next = i + 1 < n;
                        c.visible = c.loop_var.clone();
                        c.index = i;
                    }
                    let r = self.visit_children(body, t);
                    ctx.borrow_mut().visible = None;
                    match r {
                        Ok(()) | Err(Flow::Continue) => {}
                        Err(Flow::Break) => break,
                        Err(e) => return Err(e),
                    }
                }
                return Ok(true);
            } else if self.classic != 0 {
                // Classic-compatible mode lists any other value as a one-item list of itself (`#break` silently
                // exits).
                {
                    let mut c = ctx.borrow_mut();
                    if c.loop_var.is_some() {
                        c.value = Some(listed.clone());
                        c.has_next = false;
                    }
                    c.visible = c.loop_var.clone();
                }
                let r = self.visit_children(body, t);
                ctx.borrow_mut().visible = None;
                return match r {
                    Ok(()) | Err(Flow::Break) | Err(Flow::Continue) => Ok(true),
                    Err(e) => Err(e),
                };
            } else if listed.as_hash().is_some_and(|h| h.keys().is_some()) {
                return Err(self.error(
                    "freemarker.core.NonSequenceOrCollectionException",
                    Desc::parts(vec![
                        "The value you try to list is ".into(),
                        a_or_an(&ftl_type_description(Some(listed.as_ref()))),
                        ", thus you must specify two loop variables after the \"as\"; one for the key, and another \
                         for the value, like "
                            .into(),
                        "<#... as k, v>".into(),
                        ").".into(),
                    ]),
                ));
            } else {
                let x = list_exp.unwrap();
                return Err(self.unexpected_type(
                    "freemarker.core.NonSequenceOrCollectionException",
                    x,
                    Some(&listed),
                    "sequence or collection",
                    vec![],
                ));
            }
            if items.is_empty() {
                return Ok(false);
            }
            if !has_var {
                if listed.as_collection().is_some() {
                    ctx.borrow_mut().opened = Some(items);
                }
                self.visit_children(body, t)?;
                return Ok(true);
            }
            let n = items.len();
            for (i, item) in items.into_iter().enumerate() {
                {
                    let mut c = ctx.borrow_mut();
                    c.value = item;
                    c.has_next = i + 1 < n;
                    c.visible = c.loop_var.clone();
                    c.index = i;
                }
                let r = self.visit_children(body, t);
                ctx.borrow_mut().visible = None;
                match r {
                    Ok(()) | Err(Flow::Continue) => {}
                    Err(Flow::Break) => break,
                    Err(e) => return Err(e),
                }
            }
            Ok(true)
        } else {
            let pairs: Vec<(Option<Model>, Option<Model>)>;
            if let Some(kvps) = listed.as_hash().and_then(|h| h.key_value_pairs()) {
                // `TemplateHashModelEx2.keyValuePairIterator()`.
                pairs = kvps.map_err(|e| self.model_error(e))?;
            } else if let Some(h) = listed.as_hash().filter(|h| h.keys().is_some()) {
                let keys = h.keys().unwrap().map_err(|e| self.model_error(e))?;
                let values = match h.values() {
                    Some(v) => Some(v.map_err(|e| self.model_error(e))?),
                    None => None,
                };
                let mut v = Vec::new();
                let keys_len = keys.len();
                for k in keys {
                    let ks = match k.as_scalar() {
                        Some(s) => s.get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default(),
                        None => {
                            // `_MessageUtil.newKeyValuePairListingNonStringKeyExceptionMessage`.
                            return Err(self.error(
                                "freemarker.core._TemplateModelException",
                                Desc::new(format!(
                                    "When listing key-value pairs of traditional hash implementations, all keys \
                                     must be strings, but one of them was {}.",
                                    a_or_an(&ftl_type_description(Some(k.as_ref())))
                                ))
                                .tip(format!(
                                    "The listed value's TemplateModel class was {}, which doesn't implement {}, \
                                     which leads to this restriction.",
                                    crate::model::short_class_name(listed.class_name()),
                                    crate::model::short_class_name("freemarker.template.TemplateHashModelEx2")
                                )),
                            ));
                        }
                    };
                    let val = match &values {
                        Some(vals) if vals.len() == keys_len => vals[v.len()].clone(),
                        _ => h.get(&ks).map_err(|e| self.model_error(e))?,
                    };
                    v.push((Some(k), val));
                }
                pairs = v;
            } else if listed.as_collection().is_some() || listed.as_sequence().is_some() {
                return Err(self.error(
                    "freemarker.core.NonSequenceOrCollectionException",
                    Desc::parts(vec![
                        "The value you try to list is ".into(),
                        a_or_an(&ftl_type_description(Some(listed.as_ref()))),
                        ", thus you must specify only one loop variable after the \"as\" (there's no separate key \
                         and value)."
                            .into(),
                    ]),
                ));
            } else {
                let x = list_exp.unwrap();
                return Err(self.unexpected_type(
                    "freemarker.core.NonExtendedHashException",
                    x,
                    Some(&listed),
                    "extended hash",
                    vec![],
                ));
            }
            if pairs.is_empty() {
                return Ok(false);
            }
            if !has_var {
                self.visit_children(body, t)?;
                return Ok(true);
            }
            let n = pairs.len();
            for (i, (k, v)) in pairs.into_iter().enumerate() {
                {
                    let mut c = ctx.borrow_mut();
                    c.value = k;
                    c.value2 = v;
                    c.has_next = i + 1 < n;
                    c.visible = c.loop_var.clone();
                    c.index = i;
                }
                let r = self.visit_children(body, t);
                ctx.borrow_mut().visible = None;
                match r {
                    Ok(()) | Err(Flow::Continue) => {}
                    Err(Flow::Break) => break,
                    Err(e) => return Err(e),
                }
            }
            Ok(true)
        }
    }

    /// `Items.accept`.
    fn items(&mut self, e: &Element, t: &TRef, loop_var: &str, loop_var2: Option<&str>) -> R<()> {
        let Some(ctx) = self.closest_iteration() else {
            return Err(self.misc_error(Desc::new("#items must be inside a #list block.")));
        };
        {
            let mut c = ctx.borrow_mut();
            if c.already_entered {
                drop(c);
                return Err(
                    self.misc_error(Desc::new("The #items directive was already entered earlier for this listing."))
                );
            }
            c.already_entered = true;
            c.loop_var = Some(loop_var.to_string());
            c.loop_var2 = loop_var2.map(str::to_string);
        }
        let r = self.iterate(&ctx, e, t, None);
        {
            let mut c = ctx.borrow_mut();
            c.loop_var = None;
            c.loop_var2 = None;
        }
        r.map(|_| ())
    }

    // ---- #switch ----

    fn switch(&mut self, e: &Element, t: &TRef, exp: &Expr, first_case: usize) -> R<()> {
        let mut processed = false;
        let cases = &e.children;
        let default_case = cases[first_case..].iter().find(|c| matches!(c.kind, ElementKind::Case { condition: None }));
        let r = (|| -> R<()> {
            for c in &cases[first_case..] {
                let ElementKind::Case { condition } = &c.kind else { continue };
                let matched = if processed {
                    true
                } else {
                    match condition {
                        Some(cond) => self.compare_equals_for_switch(exp, cond)?,
                        None => false,
                    }
                };
                if matched {
                    self.visit(c, t)?;
                    processed = true;
                }
            }
            if !processed {
                if let Some(d) = default_case {
                    self.visit(d, t)?;
                }
            }
            Ok(())
        })();
        match r {
            Err(Flow::Break) | Err(Flow::Continue) => Ok(()),
            other => other,
        }
    }

    // ---- Assignments ----

    fn eval_namespace(&mut self, x: &Expr) -> R<Rc<Namespace>> {
        let v = self.eval(x)?;
        match &v {
            Some(m) => {
                if let Some(ns) = namespace_of(m) {
                    return Ok(ns);
                }
                Err(self.unexpected_type("freemarker.core.NonNamespaceException", x, v.as_ref(), "namespace", vec![]))
            }
            None => Err(self.invalid_reference(x)),
        }
    }

    /// `setVariable`: in the current namespace.
    pub fn set_variable(&mut self, name: &str, value: Model) {
        self.current_ns.put(name, value);
    }

    /// `setGlobalVariable`.
    pub fn set_global_variable(&mut self, name: &str, value: Model) {
        self.global_ns.put(name, value);
    }

    /// `setLocalVariable`; `false` when no macro is executing (FreeMarker's `IllegalStateException`).
    pub fn set_local_variable(&mut self, name: &str, value: Model) -> bool {
        match &self.macro_ctx {
            Some(ctx) => {
                ctx.locals.borrow_mut().insert(name.to_string(), Some(value));
                true
            }
            None => false,
        }
    }

    pub(crate) fn set_scoped(&mut self, scope: Scope, name: &str, value: Model, ns: Option<Rc<Namespace>>) -> R<()> {
        match scope {
            Scope::Namespace => ns.unwrap_or_else(|| self.current_ns.clone()).put(name, value),
            Scope::Global => self.global_ns.put(name, value),
            Scope::Local => match &self.macro_ctx {
                Some(ctx) => {
                    ctx.locals.borrow_mut().insert(name.to_string(), Some(value));
                }
                None => {
                    return Err(self.misc_error(Desc::new("Not executing macro body")));
                }
            },
        }
        Ok(())
    }

    /// `Assignment.accept`.
    fn assignment(&mut self, e: &Element, ns: Option<Rc<Namespace>>) -> R<()> {
        let ElementKind::Assignment { var_name, op, value, scope, namespace } = &e.kind else { unreachable!() };
        let ns = match (ns, namespace) {
            (Some(n), _) => Some(n),
            (None, Some(x)) => Some(self.eval_namespace(x)?),
            _ => None,
        };
        use crate::ast::AssignOp;
        let result: Model = if *op == AssignOp::Equals {
            let v = value.as_ref().unwrap();
            match self.eval(v)? {
                Some(m) => m,
                // Classic-compatible mode assigns "".
                None if self.classic != 0 => SimpleScalar::model(""),
                None => return Err(self.invalid_reference(v)),
            }
        } else {
            let lhs = match scope {
                Scope::Namespace => ns.as_ref().unwrap_or(&self.current_ns).get(var_name),
                Scope::Global => self.global_ns.get(var_name),
                Scope::Local => {
                    self.macro_ctx.as_ref().and_then(|c| c.locals.borrow().get(var_name).cloned().flatten())
                }
            };
            let lhs = match lhs {
                None if self.classic != 0 && *op == AssignOp::PlusEquals => Some(SimpleScalar::model("")),
                lhs => lhs,
            };
            let Some(lhs) = lhs else {
                let scope_name = match scope {
                    Scope::Namespace => "template namespace",
                    Scope::Global => "global scope",
                    Scope::Local => "local scope",
                };
                let mut d = Desc::parts(vec![
                    "The target variable of the assignment, ".into(),
                    jquote(var_name),
                    format!(", was null or missing in the {scope_name}, and the \""),
                    describe::assign_op_string(*op).into(),
                    "\" operator must get its value from there before assigning to it.".into(),
                ]);
                if var_name.starts_with('$') {
                    d = d.tip(
                        "Variable references must not start with \"$\", unless the \"$\" is really part of the variable name.",
                    );
                }
                d = d.tip(Tip::Parts(
                    [
                        "If the target variable is known to be legally null or missing sometimes, instead of something like ",
                        "<#assign x += 1>",
                        ", you could write ",
                        "<#if x??>",
                        "<#assign x += 1>",
                        "</#if>",
                        " or ",
                        "<#assign x = (x!0) + 1>",
                    ]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
                ));
                return Err(self.error("freemarker.core.InvalidReferenceException", d));
            };
            match op {
                AssignOp::PlusEquals => {
                    let v = value.as_ref().unwrap();
                    let r = match self.eval(v)? {
                        None if self.classic != 0 => Some(SimpleScalar::model("")),
                        r => r,
                    };
                    self.add_concat_values(Some(lhs), None, r, Some(v), Some(var_name), None)?
                }
                AssignOp::PlusPlus | AssignOp::MinusMinus => {
                    let n = self.assignment_target_number(&lhs, var_name)?;
                    let one = Number::Int(1);
                    let r = if *op == AssignOp::PlusPlus {
                        crate::number::engine::add(&n, &one)
                    } else {
                        crate::number::engine::subtract(&n, &one)
                    };
                    SimpleNumber::model(r.map_err(|m| self.misc_error(Desc::new(m)))?)
                }
                AssignOp::Arithmetic(aop) => {
                    let n = self.assignment_target_number(&lhs, var_name)?;
                    let v = value.as_ref().unwrap();
                    let rn = self.eval_to_number(v)?;
                    SimpleNumber::model(self.arithmetic(*aop, &n, &rn, v)?)
                }
                AssignOp::Equals => unreachable!(),
            }
        };
        self.set_scoped(*scope, var_name, result, ns)
    }

    fn assignment_target_number(&self, lhs: &Model, var_name: &str) -> R<Number> {
        match lhs.as_number() {
            Some(n) => n.get_as_number().map_err(|e| self.model_error(e)),
            None => {
                let d = Desc::parts(vec![
                    "Expected ".into(),
                    a_or_an("number"),
                    ", but assignment target variable ".into(),
                    jquote(var_name),
                    " has evaluated to ".into(),
                    a_or_an(&ftl_type_description(Some(lhs.as_ref()))),
                    ".".into(),
                ]);
                Err(self.error("freemarker.core.NonNumericalException", d))
            }
        }
    }

    /// `PropertySetting.accept` for the settings this port implements.
    fn setting(&mut self, key: &str, value: &Expr) -> R<()> {
        let v = self.eval(value)?;
        let s = match &v {
            Some(m) if m.as_scalar().is_some() => {
                m.as_scalar().unwrap().get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default()
            }
            Some(m) if m.as_boolean().is_some() => {
                if m.as_boolean().unwrap().get_as_boolean().map_err(|e| self.model_error(e))? {
                    "true"
                } else {
                    "false"
                }
                .into()
            }
            Some(m) if m.as_number().is_some() => {
                m.as_number().unwrap().get_as_number().map_err(|e| self.model_error(e))?.to_java_string()
            }
            _ => self.eval_to_plain_text(value)?,
        };
        let snake = {
            let mut o = String::new();
            for c in key.chars() {
                if c.is_ascii_uppercase() {
                    o.push('_');
                    o.push(c.to_ascii_lowercase());
                } else {
                    o.push(c);
                }
            }
            o
        };
        match snake.as_str() {
            "locale" => {
                let l = numfmt::deduce_locale(&s);
                let mut d = self.dates.borrow_mut();
                d.locale = l.clone();
                d.clear_cache();
                self.locale = l;
            }
            "boolean_format" => self.boolean_format = s,
            // Validated when used, as `Configurable.setNumberFormat` stores any string.
            "number_format" => {
                self.number_format = s;
                self.default_c.set(None);
            }
            "c_format" => {
                // `PropertySetting`'s value safety check, then `Configurable.setSetting`.
                if !(s.starts_with('@')
                    || numfmt::CFormat::standard(&s, self.cfg.incompatible_improvements).is_some()
                    || s == "default")
                {
                    return Err(self.error(
                        "freemarker.template.TemplateException",
                        Desc::new(format!(
                            "It's not allowed to set \"{key}\" to {} in a template. Use a standard c format name \
                             (\"JavaScript or JSON\", \"JSON\", \"JavaScript\", \"Java\", \"XS\", \"legacy\"), or \
                             registered custom  c format name after a \"@\".",
                            jquote(&s)
                        )),
                    ));
                }
                match numfmt::CFormat::standard(&s, self.cfg.incompatible_improvements) {
                    Some(c) => self.c_format = c,
                    // "default" can only be set on a Configuration; a template can't register custom c formats.
                    None => {
                        return Err(self.error(
                            "freemarker.core.Configurable$SettingValueAssignmentException",
                            Desc::new(format!(
                                "Failed to set FreeMarker configuration setting {} to value {}; see cause exception.",
                                jquote(&snake),
                                jquote(&s)
                            )),
                        ));
                    }
                }
            }
            "time_zone" | "sql_date_and_time_time_zone" => {
                // `parseTimeZoneSettingValue`: "JVM default", else `TimeZone.getTimeZone` (GMT for an unknown ID).
                let tz = || {
                    if s.eq_ignore_ascii_case("JVM default") {
                        java_compat::util::TimeZone::default_zone()
                    } else {
                        java_compat::util::TimeZone::get(&s)
                    }
                };
                let mut d = self.dates.borrow_mut();
                if snake == "time_zone" {
                    d.time_zone = tz();
                } else {
                    d.sql_time_zone = if s == "null" { None } else { Some(tz()) };
                }
                d.clear_cache();
            }
            "date_format" | "time_format" | "datetime_format" => {
                let mut d = self.dates.borrow_mut();
                match snake.as_str() {
                    "date_format" => d.date_format = s,
                    "time_format" => d.time_format = s,
                    _ => d.datetime_format = s,
                }
                d.clear_cache();
            }
            "classic_compatible" => {
                // `Configurable.setSetting`: an integer when it starts with a digit, '+' or '-' (0 to 2), else
                // `StringUtil.getYesNo`; anything else fails as the IllegalArgumentException it throws, wrapped.
                let first = s.chars().next();
                let v = if first.is_some_and(|c| c.is_ascii_digit() || c == '+' || c == '-') {
                    s.strip_prefix('+').unwrap_or(&s).parse::<i32>().ok().filter(|v| (0..=2).contains(v))
                } else {
                    let y = s.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(&s).to_ascii_lowercase();
                    match y.as_str() {
                        "y" | "yes" | "t" | "true" => Some(1),
                        "n" | "no" | "f" | "false" => Some(0),
                        _ => None,
                    }
                };
                match v {
                    Some(v) => self.classic = v as u8,
                    None => {
                        return Err(self.error(
                            "freemarker.core.Configurable$SettingValueAssignmentException",
                            Desc::new(format!(
                                "Failed to set FreeMarker configuration setting {} to value {}; see cause exception.",
                                jquote(&snake),
                                jquote(&s)
                            )),
                        ));
                    }
                }
            }
            "url_escaping_charset" => self.encodings.borrow_mut().url_escaping_charset = Some(s),
            "output_encoding" => self.encodings.borrow_mut().output_encoding = Some(s),
            _ => {
                return Err(self.misc_error(Desc::new(format!(
                    "#setting {key}={} is not supported by freemarker-rs yet.",
                    jquote(&s)
                ))));
            }
        }
        Ok(())
    }

    /// The `c_format` the `c` number format resolves to when it is the `number_format` (`getTemplateNumberFormat()`'s
    /// cached format): resolved on first use after the `number_format` was set.
    pub(crate) fn default_c_format(&self) -> numfmt::CFormat {
        numfmt::default_c_format(&self.number_format, &self.default_c, self.c_format)
    }

    /// `sizeBI.countingLimit` of the `?size` expression `e` (see [`Self::size_limits`]).
    pub(crate) fn size_counting_limit(&self, e: &Expr) -> Option<usize> {
        self.size_limits.iter().rev().find(|(p, _)| std::ptr::eq(*p, e)).map(|(_, l)| *l)
    }

    /// `.error`.
    pub(crate) fn current_recovered_error(&self) -> R<String> {
        match self.recovered_errors.last() {
            Some(m) => Ok(m.clone()),
            None => Err(self.misc_error(Desc::new(".error is not available outside of a #recover block"))),
        }
    }

    /// `formatNumberToPlainText` with the `number_format` setting (`getTemplateNumberFormat(exp, false)`), blaming
    /// `x` when the format string is malformed.
    pub(crate) fn format_number(&self, n: &Number, x: Option<&Expr>) -> R<String> {
        self.format_number_as(n, x, "freemarker.core._MiscTemplateException")
    }

    /// [`Self::format_number`] with the exception class a malformed format string raises
    /// (`getTemplateNumberFormat(exp, useTempModelExc)`).
    pub(crate) fn format_number_as(&self, n: &Number, x: Option<&Expr>, class: &str) -> R<String> {
        let f = numfmt::number_format(
            &self.number_format,
            &self.locale,
            self.default_c_format(),
            self.cfg.incompatible_improvements,
        )
        .map_err(|m| {
            let mut d = Desc::parts(vec![
                "Failed to get number format object for the current number format string, ".into(),
                jquote(&self.number_format),
                ": ".into(),
                m.into(),
            ]);
            if let Some(x) = x {
                d = d.blame(x, self.expr_location(x));
            }
            self.error(class, d)
        })?;
        // `formatNumberToPlainText(Number, BackwardCompatibleTemplateNumberFormat, exp)`.
        f.format(n).map_err(|m| {
            let mut d = Desc::parts(vec![
                "Failed to format number with ".into(),
                jquote(&self.number_format),
                ": ".into(),
                m.into(),
            ]);
            if let Some(x) = x {
                d = d.blame(x, self.expr_location(x));
            }
            self.misc_error(d)
        })
    }

    // ---- Macros ----

    fn import_macros(&mut self, t: &TRef) {
        for &m in &t.macros {
            let e = unsafe { &*m };
            self.visit_macro_def(e, t);
        }
    }

    /// `visitMacroDef`.
    fn visit_macro_def(&mut self, e: &Element, t: &TRef) {
        let ElementKind::Macro { name, .. } = &e.kind else { unreachable!() };
        self.macro_ns.insert(e as *const Element, self.current_ns.clone());
        let m: Model = Rc::new(MacroModel { elem: e as *const Element, template: t.clone(), with_args: None });
        self.current_ns.put(name, m);
    }

    /// `UnifiedCall.accept`.
    fn unified_call(&mut self, e: &Element, t: &TRef) -> R<()> {
        let ElementKind::UnifiedCall { name_exp, positional_args, named_args, body_params, .. } = &e.kind else {
            unreachable!()
        };
        let callee = self.eval(name_exp)?;
        let Some(callee) = callee else { return Err(self.invalid_reference(name_exp)) };
        if let Some(m) = macro_of(&callee) {
            if m.is_function() {
                return Err(self.misc_error(Desc::parts(vec![
                    "Routine ".into(),
                    jquote(m.name()),
                    " is a function, not a directive. Functions can only be called from expressions, like in ".into(),
                    "${f()}, ${x + f()} or ".into(),
                    "<@someDirective someParam=f() />".into(),
                    ".".into(),
                ])));
            }
            let has_body = !e.children.is_empty();
            let call_place = if has_body { Some((e as *const Element, t.clone())) } else { None };
            return self.invoke_macro(
                m,
                named_args.as_deref(),
                positional_args.as_deref().map(Positional::Exprs),
                body_params.clone(),
                call_place,
                Some((e as *const Element, t.clone())),
            );
        }
        if callee.as_directive().is_none() && callee.as_transform().is_some() {
            // Environment.visitAndTransform: no loop variables, positional arguments ignored.
            let mut params = Vec::new();
            if let Some(args) = named_args {
                for (k, v) in java_hash_map_order(args) {
                    let val = self.eval(v)?;
                    params.push((k.clone(), val));
                }
            }
            let body = if e.children.is_empty() { None } else { Some((e as *const Element, t.clone())) };
            let mut call = DirectiveCall { env: self, params, loop_vars: Vec::new(), body, body_params: None };
            return callee.as_transform().unwrap().transform(&mut call);
        }
        if callee.as_directive().is_some() {
            let mut params = Vec::new();
            if let Some(args) = named_args {
                for (k, v) in java_hash_map_order(args) {
                    let val = self.eval(v)?;
                    params.push((k.clone(), val));
                }
            }
            let names = body_params.clone().unwrap_or_default();
            let vars = Rc::new(RefCell::new(names.iter().map(|n| (n.clone(), None)).collect::<Vec<_>>()));
            let pushed = !names.is_empty();
            if pushed {
                self.locals.push(Local::Vars(vars.clone()));
            }
            let body = if e.children.is_empty() { None } else { Some((e as *const Element, t.clone())) };
            let callee2 = callee.clone();
            let d = callee2.as_directive().unwrap();
            let mut call = DirectiveCall {
                env: self,
                params,
                loop_vars: vec![None; names.len()],
                body,
                body_params: if pushed { Some(vars) } else { None },
            };
            let r = d.execute(&mut call);
            if pushed {
                self.locals.pop();
            }
            return r;
        }
        Err(self.unexpected_type(
            "freemarker.core.NonUserDefinedDirectiveLikeException",
            name_exp,
            Some(&callee),
            "user-defined directive, transform or macro",
            vec![],
        ))
    }

    /// `invokeMacroOrFunctionCommonPart` (incompatible_improvements < 2.3.28: the macro is pushed before the
    /// arguments are evaluated).
    pub(crate) fn invoke_macro(
        &mut self,
        m: Rc<MacroModel>,
        named: Option<&[(String, Expr)]>,
        positional: Option<Positional<'_>>,
        body_params: Option<Vec<String>>,
        call_place: Option<(*const Element, TRef)>,
        call_element: Option<(*const Element, TRef)>,
    ) -> R<()> {
        let caller_template = match &call_element {
            Some((_, t)) => t.clone(),
            None => self.expr_template.clone(),
        };
        let me = m.element();
        let ElementKind::Macro { name, params, catch_all, function, requires_args, .. } = &me.kind else {
            unreachable!()
        };
        let mt = m.template.clone();
        self.push(me, &mt, false);
        self.stack.last_mut().unwrap().with_args = m.with_args.is_some();
        let r = (|| -> R<()> {
            let ctx = Rc::new(MacroCtx {
                locals: RefCell::new(IndexMap::new()),
                call_place: call_place.clone(),
                caller_template: caller_template.clone(),
                nested_ns: self.current_ns.clone(),
                nested_params: body_params.clone(),
                prev_locals: RefCell::new(Vec::new()),
                prev_ctx: self.macro_ctx.clone(),
                args: RefCell::new(None),
            });
            self.set_macro_args(&m, &ctx, named, positional)?;
            *ctx.prev_locals.borrow_mut() = std::mem::take(&mut self.locals);
            let prev_ctx = self.macro_ctx.replace(ctx.clone());
            let macro_ns = self.macro_ns.get(&m.elem).cloned().unwrap_or_else(|| self.current_ns.clone());
            let prev_ns = std::mem::replace(&mut self.current_ns, macro_ns);
            let prev_t = std::mem::replace(&mut self.expr_template, mt.clone());
            let r = (|| -> R<()> {
                self.apply_defaults(&ctx, name, params, *function)?;
                if *requires_args {
                    self.set_args_special_variable(&ctx, params, catch_all.as_deref(), *function)?;
                }
                self.visit_children(me, &mt)
            })();
            self.expr_template = prev_t;
            self.current_ns = prev_ns;
            let ctx = self.macro_ctx.take().unwrap();
            self.macro_ctx = prev_ctx;
            self.locals = std::mem::take(&mut *ctx.prev_locals.borrow_mut());
            match r {
                Ok(()) | Err(Flow::Return) => Ok(()),
                Err(e) => Err(e),
            }
        })();
        self.stack.pop();
        r
    }

    /// `setMacroContextLocalsFromArguments`: the `?with_args` arguments, then the call's named or positional ones
    /// (evaluated in the caller's context), then the `?with_args_last` ones.
    fn set_macro_args(
        &mut self,
        m: &MacroModel,
        ctx: &Rc<MacroCtx>,
        named: Option<&[(String, Expr)]>,
        positional: Option<Positional<'_>>,
    ) -> R<()> {
        let ElementKind::Macro { name, params, catch_all, function, .. } = &m.element().kind else { unreachable!() };
        let what = if *function { "Function " } else { "Macro " };
        let declared = |k: &str| params.iter().any(|(p, _)| p == k);
        let undeclared = |env: &Self, k: &str| {
            env.misc_error(Desc::parts(vec![
                what.into(),
                jquote(name),
                " has no parameter with name ".into(),
                jquote(k),
                ". Valid parameter names are: ".into(),
                params.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>().join(", "),
            ]))
        };
        let too_many = |env: &Self, n: usize| {
            env.misc_error(Desc::parts(vec![
                what.into(),
                jquote(name),
                " only accepts ".into(),
                params.len().to_string(),
                " parameters, but got ".into(),
                n.to_string(),
                ".".into(),
            ]))
        };
        let both = |env: &Self| {
            env.misc_error(Desc::parts(vec![
                what.into(),
                jquote(name),
                " call can't have both named and positional arguments that has to go into catch-all parameter.".into(),
            ]))
        };
        let set = |k: &str, v: Option<Model>| {
            ctx.locals.borrow_mut().insert(k.to_string(), v);
        };
        let init_named = || {
            let h = Rc::new(SimpleHash::new());
            ctx.locals.borrow_mut().insert(catch_all.clone().unwrap(), Some(h.clone() as Model));
            h
        };
        let init_positional = || {
            let sq = Rc::new(SimpleSequence::new(Vec::new()));
            ctx.locals.borrow_mut().insert(catch_all.clone().unwrap(), Some(sq.clone() as Model));
            sq
        };
        let put = |h: &SimpleHash, k: &str, v: Option<Model>| match v {
            Some(v) => h.put(k, v),
            None => h.put_null(k),
        };
        let mut named_ca: Option<Rc<SimpleHash>> = None;
        let mut positional_ca: Option<Rc<SimpleSequence>> = None;
        let mut next_positional = 0;
        let wa = m.with_args.clone();
        let mut order_last_by_name: Option<Vec<(String, Option<Model>)>> = None;
        let mut with_positional: Vec<Option<Model>> = Vec::new();
        if let Some(wa) = &wa {
            if let Some(by_name) = &wa.by_name {
                for (k, v) in hash_pairs(by_name).map_err(|e| self.model_error(e))? {
                    let k = match k.as_ref().and_then(|k| k.as_scalar()) {
                        Some(sc) => sc.get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default(),
                        None => {
                            return Err(self.model_error(ModelError::new(format!(
                                "Expected string keys in the \"with args\" hash, but one of the keys was {}.",
                                a_or_an(&ftl_type_description(k.as_ref().map(|k| k.as_ref())))
                            ))));
                        }
                    };
                    if declared(&k) {
                        set(&k, v);
                    } else if catch_all.is_some() {
                        let h = named_ca.get_or_insert_with(init_named).clone();
                        if wa.order_last {
                            order_last_by_name.get_or_insert_with(Vec::new).push((k, v));
                        } else {
                            put(&h, &k, v);
                        }
                    } else {
                        return Err(undeclared(self, &k));
                    }
                }
            } else if let Some(by_position) = &wa.by_position {
                let sq = by_position.as_sequence().unwrap();
                let n = sq.size().map_err(|e| self.model_error(e))?;
                for i in 0..n {
                    with_positional.push(sq.get(i).map_err(|e| self.model_error(e))?);
                }
                if !wa.order_last {
                    if params.len() < n && catch_all.is_none() {
                        return Err(too_many(self, n));
                    }
                    for v in with_positional.drain(..) {
                        if next_positional < params.len() {
                            set(&params[next_positional].0, v);
                            next_positional += 1;
                        } else {
                            positional_ca.get_or_insert_with(init_positional).items.borrow_mut().push(v);
                        }
                    }
                } else {
                    if named.is_some_and(|a| !a.is_empty()) && n != 0 {
                        return Err(self.misc_error(Desc::new(
                            "Call can't pass parameters by name, as there's \"with args last\" in effect that \
                             specifies parameters by position.",
                        )));
                    }
                    if catch_all.is_none() {
                        let total = positional.as_ref().map_or(0, |p| p.len()) + n;
                        if total > params.len() {
                            return Err(too_many(self, total));
                        }
                    }
                }
            }
        }
        let by_position = wa.as_ref().is_some_and(|w| w.by_position.is_some());
        let by_name = wa.as_ref().is_some_and(|w| w.by_name.is_some());
        if let Some(named) = named {
            if catch_all.is_some() && named_ca.is_none() && positional_ca.is_none() {
                // `<@m />` with a by-position `?with_args` is a by-position call.
                if named.is_empty() && by_position {
                    positional_ca = Some(init_positional());
                } else {
                    named_ca = Some(init_named());
                }
            }
            for (k, v) in java_hash_map_order(named) {
                let is_declared = declared(k);
                if is_declared || named_ca.is_some() {
                    let val = self.eval(v)?;
                    if is_declared {
                        set(k, val);
                    } else {
                        put(named_ca.as_ref().unwrap(), k, val);
                    }
                } else if positional_ca.is_some() {
                    return Err(both(self));
                } else {
                    return Err(undeclared(self, k));
                }
            }
        } else if let Some(positional) = positional {
            if catch_all.is_some() && positional_ca.is_none() && named_ca.is_none() {
                if positional.len() == 0 && by_name {
                    named_ca = Some(init_named());
                } else {
                    positional_ca = Some(init_positional());
                }
            }
            let total = positional.len() + next_positional;
            if params.len() < total && positional_ca.is_none() {
                return Err(if named_ca.is_some() { both(self) } else { too_many(self, total) });
            }
            for i in 0..positional.len() {
                let val = match &positional {
                    Positional::Exprs(a) => self.eval(&a[i])?,
                    Positional::Values(v) => v[i].clone(),
                };
                if next_positional < params.len() {
                    set(&params[next_positional].0, val);
                    next_positional += 1;
                } else {
                    positional_ca.as_ref().unwrap().items.borrow_mut().push(val);
                }
            }
        }
        if wa.as_ref().is_some_and(|w| w.order_last) {
            if let Some(pairs) = order_last_by_name {
                let h = named_ca.as_ref().unwrap();
                for (k, v) in pairs {
                    if !h.map.borrow().contains_key(&k) {
                        put(h, &k, v);
                    }
                }
            } else if by_position {
                for v in with_positional {
                    if next_positional < params.len() {
                        set(&params[next_positional].0, v);
                        next_positional += 1;
                    } else {
                        positional_ca.get_or_insert_with(init_positional).items.borrow_mut().push(v);
                    }
                }
            }
        }
        Ok(())
    }

    /// The end of `checkParamsSetAndApplyDefaults`: `.args`, the parameters in declaration order and then the
    /// catch-all parameter's values, as a sequence for a function and a hash for a macro.
    fn set_args_special_variable(
        &mut self,
        ctx: &Rc<MacroCtx>,
        params: &[(String, Option<Expr>)],
        catch_all: Option<&str>,
        function: bool,
    ) -> R<()> {
        let locals = ctx.locals.borrow().clone();
        let draft: Vec<Option<Model>> = params.iter().map(|(p, _)| locals.get(p).cloned().flatten()).collect();
        let catch_all_value = catch_all.and_then(|c| locals.get(c).cloned().flatten());
        let value: Model = if function {
            let mut items = draft;
            if let Some(ca) = &catch_all_value {
                let sq = ca.as_sequence().unwrap();
                for i in 0..sq.size().map_err(|e| self.model_error(e))? {
                    items.push(sq.get(i).map_err(|e| self.model_error(e))?);
                }
            }
            Rc::new(SimpleSequence::new(items))
        } else {
            let h = SimpleHash::new();
            for ((p, _), v) in params.iter().zip(draft) {
                match v {
                    Some(v) => h.put(p, v),
                    None => h.put_null(p),
                }
            }
            if let Some(ca) = &catch_all_value {
                if let Some(sq) = ca.as_sequence() {
                    if sq.size().map_err(|e| self.model_error(e))? != 0 {
                        return Err(self.misc_error(Desc::new(
                            "The macro can only by called with named arguments, because it uses both .args and a \
                             non-empty catch-all parameter.",
                        )));
                    }
                } else {
                    for (k, v) in hash_pairs(ca).map_err(|e| self.model_error(e))? {
                        let k = k.and_then(|k| k.as_scalar().and_then(|s| s.get_as_string().ok().flatten()));
                        match (k, v) {
                            (Some(k), Some(v)) => h.put(&k, v),
                            (Some(k), None) => h.put_null(&k),
                            _ => {}
                        }
                    }
                }
            }
            Rc::new(h)
        };
        *ctx.args.borrow_mut() = Some(value);
        Ok(())
    }

    /// `checkParamsSetAndApplyDefaults`.
    fn apply_defaults(
        &mut self,
        ctx: &Rc<MacroCtx>,
        name: &str,
        params: &[(String, Option<Expr>)],
        function: bool,
    ) -> R<()> {
        loop {
            let mut resolved = false;
            let mut unresolved: Option<&Expr> = None;
            let mut first_ire: Option<Flow> = None;
            for (i, (p, default)) in params.iter().enumerate() {
                let current = ctx.locals.borrow().get(p).cloned();
                if current.as_ref().is_some_and(|v| v.is_some()) {
                    continue;
                }
                match default {
                    Some(d) => match self.eval(d) {
                        Ok(Some(v)) => {
                            ctx.locals.borrow_mut().insert(p.clone(), Some(v));
                            resolved = true;
                        }
                        Ok(None) => {
                            if unresolved.is_none() && first_ire.is_none() {
                                unresolved = Some(d);
                            }
                        }
                        Err(Flow::Error(e)) if e.class == "freemarker.core.InvalidReferenceException" => {
                            if unresolved.is_none() && first_ire.is_none() {
                                first_ire = Some(Flow::Error(e));
                            }
                        }
                        Err(e) => return Err(e),
                    },
                    // Classic-compatible mode leaves a missing required parameter unset.
                    None if self.classic != 0 => {}
                    None => {
                        let specified = current.is_some();
                        let mut d = Desc::parts(vec![
                            "When calling ".into(),
                            if function { "function" } else { "macro" }.into(),
                            " ".into(),
                            jquote(name),
                            ", required parameter ".into(),
                            jquote(p),
                            " (parameter #".into(),
                            (i + 1).to_string(),
                            ") was ".into(),
                            if specified { "specified, but had null/missing value." } else { "not specified." }.into(),
                        ]);
                        d = if specified {
                            d.tip(
                                "If the parameter value expression on the caller side is known to be legally \
                                 null/missing, you may want to specify a default value for it with the \"!\" \
                                 operator, like paramValue!defaultValue.",
                            )
                        } else {
                            d.tip(Tip::Parts(vec![
                                "If the omission was deliberate, you may consider making the parameter optional in \
                                 the macro by specifying a default value for it, like "
                                    .into(),
                                "<#macro macroName paramName=defaultExpr>".into(),
                                ")".into(),
                            ]))
                        };
                        return Err(self.misc_error(d));
                    }
                }
            }
            let has_unresolved = unresolved.is_some() || first_ire.is_some();
            if has_unresolved && resolved {
                continue;
            }
            if let Some(e) = first_ire {
                return Err(e);
            }
            if let (Some(d), 0) = (unresolved, self.classic) {
                return Err(self.invalid_reference(d));
            }
            return Ok(());
        }
    }

    /// `BodyInstruction.accept` / `invokeNestedContent`.
    fn nested(&mut self, params: Option<&[Expr]>) -> R<()> {
        let Some(ctx) = self.macro_ctx.clone() else { return Ok(()) };
        let Some((call_elem, call_t)) = ctx.call_place.clone() else {
            // Still evaluate nothing; no nested content.
            return Ok(());
        };
        let mut values = Vec::new();
        if let Some(ps) = params {
            for p in ps {
                values.push(self.eval(p)?);
            }
        }
        let prev_ctx = std::mem::replace(&mut self.macro_ctx, ctx.prev_ctx.clone());
        let prev_ns = std::mem::replace(&mut self.current_ns, ctx.nested_ns.clone());
        // The nested content's namespace's template becomes the (legacy) parent while it runs (`.template_name`).
        let parent = self.current_ns.template.clone().unwrap_or_else(|| self.include_parent.clone());
        let prev_parent = std::mem::replace(&mut self.include_parent, parent);
        let prev_locals = std::mem::replace(&mut self.locals, take_locals_copy(&ctx.prev_locals.borrow()));
        let pushed = ctx.nested_params.is_some();
        if let Some(names) = &ctx.nested_params {
            let vars: Vec<(String, Option<Model>)> =
                names.iter().enumerate().map(|(i, n)| (n.clone(), values.get(i).cloned().flatten())).collect();
            // With `fallback_on_null_loop_variable` off, a null `#nested` parameter is `TemplateNullModel`, which
            // hides the variables of the same name further out (the whole locals stack is restored below).
            let nulls: Vec<String> = if self.cfg.fallback_on_null_loop_variable {
                Vec::new()
            } else {
                vars.iter().filter(|(_, v)| v.is_none()).map(|(n, _)| n.clone()).collect()
            };
            self.locals.push(Local::Vars(Rc::new(RefCell::new(vars))));
            for n in nulls {
                self.locals.push(Local::Lambda(Rc::new((n, None))));
            }
        }
        let call_elem = unsafe { &*call_elem };
        let r = self.visit_children(call_elem, &call_t);
        if pushed {
            self.locals.pop();
        }
        self.locals = prev_locals;
        self.include_parent = prev_parent;
        self.current_ns = prev_ns;
        self.macro_ctx = prev_ctx;
        r
    }

    /// `Environment.invokeFunction`.
    pub(crate) fn invoke_function(&mut self, m: Rc<MacroModel>, args: &[Expr]) -> R<Option<Model>> {
        self.last_return = None;
        if !m.is_function() {
            return Err(self.misc_error(Desc::new("A macro cannot be called in an expression. (Functions can be.)")));
        }
        self.outs.push(String::new());
        let r = self.invoke_macro(m, None, Some(Positional::Exprs(args)), None, None, None);
        self.outs.pop();
        r?;
        Ok(self.last_return.take())
    }

    /// `Environment.invokeFunction` with arguments already evaluated (`ExpressionWithFixedResult`s).
    pub(crate) fn invoke_function_with_values(
        &mut self,
        m: Rc<MacroModel>,
        args: Vec<Option<Model>>,
    ) -> R<Option<Model>> {
        self.last_return = None;
        if !m.is_function() {
            return Err(self.misc_error(Desc::new("A macro cannot be called in an expression. (Functions can be.)")));
        }
        self.outs.push(String::new());
        let r = self.invoke_macro(m, None, Some(Positional::Values(args)), None, None, None);
        self.outs.pop();
        r?;
        Ok(self.last_return.take())
    }

    // ---- #import / #include ----

    /// `toFullTemplateName(baseName, targetName)` with the default `TemplateNameFormat` (2.3.0): a root-based name, not
    /// yet normalized (the template cache does that). A nameless template's base is the root.
    pub(crate) fn to_full_template_name(&self, base: &str, target: &str) -> String {
        // Classic-compatible mode: FM1 only had absolute names.
        if self.classic != 0 || base.is_empty() {
            return target.to_string();
        }
        template_name::to_root_based_name(base, target)
    }

    /// `getIncludedTemplateEncoding()`: the encoding of `getTemplate()` (at incompatible_improvements 2.3.0 the
    /// template being included or imported, else the main one), else the configuration's.
    fn included_template_encoding(&self) -> String {
        self.include_parent.encoding.clone().unwrap_or_else(|| self.cfg.encoding.clone())
    }

    /// `getTemplateForInclusion(name, encoding, parse = true, ...)`.
    pub(crate) fn get_template(
        &mut self,
        name: &str,
        encoding: Option<&str>,
        parse: bool,
    ) -> Result<TRef, TemplateError> {
        let encoding = encoding.map_or_else(|| self.included_template_encoding(), str::to_string);
        let mut cache = std::mem::take(&mut self.cache);
        let locale = self.locale.clone();
        let r = self.cfg.get_template_cached(&mut cache, name, Some(&locale), Some(&encoding), parse);
        self.cache = cache;
        r.map_err(|e| e.error)
    }

    fn template_loading_error(&self, kind: &str, name_exp: Option<(&Expr, &str)>, e: TemplateError) -> Flow {
        let (exp_desc, value) = match name_exp {
            Some((_, v)) => (true, v.to_string()),
            None => (false, String::new()),
        };
        let msg = if exp_desc {
            format!(
                "Template {kind} failed (for parameter value {}):\n{}",
                jquote(&value),
                match e.class.as_str() {
                    "freemarker.core.ParseException" => e.message.clone(),
                    _ => e.message.clone(),
                }
            )
        } else {
            e.message.clone()
        };
        self.misc_error(Desc::new(msg))
    }

    /// `importLib(name, namespace)`.
    pub(crate) fn import_lib(
        &mut self,
        name: &str,
        ns_var: Option<&str>,
        exp: Option<(&Expr, &str)>,
    ) -> R<Rc<Namespace>> {
        let t = match self.get_template(name, None, true) {
            Ok(t) => t,
            Err(e) => return Err(self.template_loading_error("importing", exp, e)),
        };
        self.import_loaded_lib(t, ns_var)
    }

    /// `importLib(loadedTemplate, namespace)`: the namespace of a template already loaded, keyed by its name.
    pub(crate) fn import_loaded_lib(&mut self, t: TRef, ns_var: Option<&str>) -> R<Rc<Namespace>> {
        if let Some(existing) = self.loaded_libs.get(&t.name).cloned() {
            if let Some(v) = ns_var {
                self.current_ns.put(v, existing.clone());
                // Below incompatible_improvements 2.3.24, an import in the main namespace of a library already
                // loaded elsewhere creates no global variable.
                if self.cfg.incompatible_improvements >= 2_003_024 && Rc::ptr_eq(&self.current_ns, &self.main_ns) {
                    self.global_ns.put(v, existing.clone());
                }
            }
            return Ok(existing);
        }
        let ns = Namespace::new(Some(t.clone()));
        self.loaded_libs.insert(t.name.clone(), ns.clone());
        if let Some(v) = ns_var {
            self.current_ns.put(v, ns.clone());
            if Rc::ptr_eq(&self.current_ns, &self.main_ns) {
                self.global_ns.put(v, ns.clone());
            }
        }
        let prev_ns = std::mem::replace(&mut self.current_ns, ns.clone());
        self.outs.push(String::new());
        let r = self.include_template(&t);
        self.outs.pop();
        self.current_ns = prev_ns;
        r?;
        Ok(ns)
    }

    /// `Environment.include(Template)`: the template becomes the (legacy) parent while it runs.
    fn include_template(&mut self, t: &TRef) -> R<()> {
        let prev = std::mem::replace(&mut self.include_parent, t.clone());
        self.import_macros(t);
        let root: *const Element = &t.parsed.root;
        let r = self.visit(unsafe { &*root }, t);
        self.include_parent = prev;
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn include(
        &mut self,
        name: &str,
        encoding: Option<&str>,
        ignore_missing: bool,
        parse: bool,
        exp: &Expr,
        value: &str,
    ) -> R<()> {
        let t = match self.get_template(name, encoding, parse) {
            Ok(t) => t,
            Err(e) if ignore_missing && e.class == "freemarker.template.TemplateNotFoundException" => return Ok(()),
            Err(e) => return Err(self.template_loading_error("inclusion", Some((exp, value)), e)),
        };
        self.include_template(&t)
    }
}

fn take_locals_copy(locals: &[Local]) -> Vec<Local> {
    locals
        .iter()
        .map(|l| match l {
            Local::Iter(c) => Local::Iter(c.clone()),
            Local::Vars(v) => Local::Vars(v.clone()),
            Local::Lambda(v) => Local::Lambda(v.clone()),
        })
        .collect()
}

/// The loop and macro-local variables visible under `name` (`getNullableLocalVariable`). `fallback`:
/// `fallback_on_null_loop_variable`; when off, a `#list` loop variable that is `null` hides the variables of the same
/// name further out (`TemplateNullModel`).
pub(crate) fn local_lookup(
    locals: &[Local],
    macro_ctx: Option<&Rc<MacroCtx>>,
    name: &str,
    fallback: bool,
) -> Option<Option<Model>> {
    for l in locals.iter().rev() {
        match l {
            Local::Iter(ctx) => {
                let c = ctx.borrow();
                if let Some(v) = &c.visible {
                    if let Some(rest) = name.strip_prefix(v.as_str()) {
                        match rest {
                            "" => {
                                if let Some(x) = &c.value {
                                    return Some(Some(x.clone()));
                                }
                                if !fallback {
                                    return Some(None);
                                }
                            }
                            "_index" => return Some(Some(SimpleNumber::model(c.index as i32))),
                            "_has_next" => return Some(Some(BooleanValue::model(c.has_next))),
                            _ => {}
                        }
                    }
                    if c.loop_var2.as_deref() == Some(name) {
                        if let Some(x) = &c.value2 {
                            return Some(Some(x.clone()));
                        }
                        if !fallback {
                            return Some(None);
                        }
                    }
                }
            }
            Local::Lambda(arg) => {
                if arg.0 == name {
                    return Some(arg.1.clone());
                }
            }
            Local::Vars(vars) => {
                for (n, v) in vars.borrow().iter() {
                    if n == name {
                        if let Some(v) = v {
                            return Some(Some(v.clone()));
                        }
                    }
                }
            }
        }
    }
    if let Some(ctx) = macro_ctx {
        if let Some(Some(v)) = ctx.locals.borrow().get(name) {
            return Some(Some(v.clone()));
        }
    }
    None
}

/// `StringUtil.getYesNo`.
fn get_yes_no(s: &str) -> Option<bool> {
    match s.to_lowercase().as_str() {
        "n" | "no" | "f" | "false" => Some(false),
        "y" | "yes" | "t" | "true" => Some(true),
        _ => None,
    }
}

/// `Template.LineTableBuilder`: the lines with their terminators (CRLF kept together), tabs expanded to `tab_size`.
fn line_table(source: &str, tab_size: usize) -> Vec<Vec<u16>> {
    let mut lines: Vec<Vec<u16>> = Vec::new();
    let mut buf: Vec<u16> = Vec::new();
    let mut last: u16 = 0;
    for c in source.encode_utf16() {
        if c == b'\n' as u16 || c == b'\r' as u16 {
            if last == b'\r' as u16 && c == b'\n' as u16 {
                if let Some(l) = lines.last_mut() {
                    l.push(c);
                }
            } else {
                buf.push(c);
                lines.push(std::mem::take(&mut buf));
            }
        } else if c == b'\t' as u16 && tab_size != 1 {
            let n = tab_size - (buf.len() % tab_size);
            buf.extend(std::iter::repeat_n(b' ' as u16, n));
        } else {
            buf.push(c);
        }
        last = c;
    }
    if !buf.is_empty() {
        lines.push(buf);
    }
    lines
}

fn is_shown_in_stack_trace(e: &Element) -> bool {
    matches!(
        e.kind,
        ElementKind::Interpolation { .. }
            | ElementKind::NumericalInterpolation { .. }
            | ElementKind::UnifiedCall { .. }
            | ElementKind::Import { .. }
            | ElementKind::Include { .. }
            | ElementKind::Nested(_)
            | ElementKind::Transform { .. }
            | ElementKind::Visit { .. }
            | ElementKind::Recurse { .. }
            | ElementKind::Fallback
    )
}

/// `Character.isWhitespace`.
pub fn java_is_whitespace(c: char) -> bool {
    let u = c as u32;
    matches!(u, 0x9..=0xD | 0x1C..=0x1F) || (c.is_whitespace() && !matches!(u, 0xA0 | 0x2007 | 0x202F) && u != 0x85)
}

/// `StandardCompress.StandardCompressWriter` (single-line mode off): leading and trailing white-space is dropped, a
/// white-space run becomes its line break (CR, CRLF or LF; the first one in the run) or a space.
pub fn standard_compress(s: &str) -> String {
    standard_compress_mode(s, false)
}

/// `StandardCompress.StandardCompressWriter`; in single-line mode every white-space run after the first non-white-space
/// character becomes a space. The writer's buffer size doesn't change what it writes.
pub fn standard_compress_mode(s: &str, single_line: bool) -> String {
    #[derive(PartialEq, Clone, Copy)]
    enum St {
        AtBeginning,
        SingleLine,
        Init,
        SawCr,
        Cr,
        CrLf,
        Lf,
    }
    let mut out = String::with_capacity(s.len());
    let mut in_ws = true;
    let mut st = St::AtBeginning;
    for c in s.chars() {
        if java_is_whitespace(c) {
            in_ws = true;
            match st {
                St::Init => {
                    if c == '\r' {
                        st = St::SawCr;
                    } else if c == '\n' {
                        st = St::Lf;
                    }
                }
                St::SawCr => st = if c == '\n' { St::CrLf } else { St::Cr },
                _ => {}
            }
        } else {
            if in_ws {
                in_ws = false;
                match st {
                    St::SawCr | St::Cr => out.push('\r'),
                    St::CrLf => out.push_str("\r\n"),
                    St::Lf => out.push('\n'),
                    St::AtBeginning => {}
                    St::Init | St::SingleLine => out.push(' '),
                }
                st = if single_line { St::SingleLine } else { St::Init };
            }
            out.push(c);
        }
    }
    out
}

pub(crate) fn macro_of(m: &Model) -> Option<Rc<MacroModel>> {
    let any = m.as_any()?;
    let mm = any.downcast_ref::<MacroModel>()?;
    Some(Rc::new(MacroModel { elem: mm.elem, template: mm.template.clone(), with_args: mm.with_args.clone() }))
}

pub(crate) fn namespace_of(m: &Model) -> Option<Rc<Namespace>> {
    // Namespaces are held as `Rc<Namespace>` coerced to `Model`; recover the Rc by pointer identity.
    let any = m.as_any()?;
    if any.is::<Namespace>() {
        let raw = Rc::into_raw(m.clone()) as *const Namespace;
        return Some(unsafe { Rc::from_raw(raw) });
    }
    None
}

/// `_MessageUtil.getAOrAn(s) + " " + s`.
pub fn a_or_an(s: &str) -> String {
    let lower = s.to_lowercase();
    let fc = lower.chars().next().unwrap_or(' ');
    let art = if fc == 'a' || fc == 'e' || fc == 'i' {
        "an"
    } else if fc == 'h' {
        if lower.starts_with("has") || lower.starts_with("hi") {
            "a"
        } else if lower.starts_with("ht") {
            "an"
        } else {
            "a(n)"
        }
    } else if fc == 'u' || fc == 'o' {
        "a(n)"
    } else {
        let sc = lower.chars().nth(1).unwrap_or('\0');
        if fc == 'x' && !matches!(sc, 'a' | 'e' | 'i' | 'o' | 'u') { "an" } else { "a" }
    };
    if s.is_empty() { String::new() } else { format!("{art} {s}") }
}

/// The iteration order of a `java.util.HashMap<String, ?>` filled in `entries` order (named arguments).
pub fn java_hash_map_order<V>(entries: &[(String, V)]) -> Vec<(&String, &V)> {
    let n = entries.len();
    let mut cap = 16usize;
    while n as f64 > cap as f64 * 0.75 {
        cap *= 2;
    }
    let mut v: Vec<(usize, usize, &String, &V)> = entries
        .iter()
        .enumerate()
        .map(|(i, (k, val))| {
            let h = java_string_hash(k);
            let spread = (h ^ ((h as u32) >> 16) as i32) as u32 as usize;
            (spread & (cap - 1), i, k, val)
        })
        .collect();
    v.sort_by_key(|(b, i, _, _)| (*b, *i));
    v.into_iter().map(|(_, _, k, val)| (k, val)).collect()
}

/// `String.hashCode()`.
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    h
}

pub(crate) enum StringOrMarkup {
    Str(String),
    Markup(MarkupOutput),
}

/// `TemplateModelUtils.getKeyValuePairIterator` of an extended hash: its own key-value pairs
/// (`TemplateHashModelEx2`), else its keys with `get(key)`.
pub(crate) fn hash_pairs(m: &Model) -> ModelResult<Vec<(Option<Model>, Option<Model>)>> {
    let h = m.as_hash().expect("an extended hash");
    if let Some(kvps) = h.key_value_pairs() {
        return kvps;
    }
    let keys = h.keys().expect("an extended hash")?;
    let mut v = Vec::with_capacity(keys.len());
    for k in keys {
        let ks = k.as_scalar().map(|s| s.get_as_string()).transpose()?.flatten().unwrap_or_default();
        let val = h.get(&ks)?;
        v.push((Some(k), val));
    }
    Ok(v)
}
