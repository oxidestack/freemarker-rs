//! FreeMarker's data model: the `TemplateModel` interfaces a value can implement, as facets of one Rust trait, and the
//! simple values the engine creates (`SimpleScalar`, `SimpleNumber`, `SimpleSequence`, `SimpleHash`, ...).
//!
//! A host (keycloak-rs) exposes its beans by implementing [`TemplateModel`] and the facets that apply, as
//! FreeMarker's `DefaultObjectWrapper` exposes Java beans: getters as hash keys, public methods as [`MethodModel`]s,
//! `Map`s as hashes, `List`s as sequences. A facet's `Err` is a `TemplateModelException` with that message.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::ast::OutputFormat;
use crate::number::Number;

pub type Model = Rc<dyn TemplateModel>;

/// A `TemplateModelException` thrown by a model.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelError {
    pub message: String,
    /// The exception class; `freemarker.template.TemplateModelException` unless the engine throws a subclass.
    pub class: &'static str,
}

impl ModelError {
    pub fn new(message: impl Into<String>) -> ModelError {
        ModelError { message: message.into(), class: "freemarker.template.TemplateModelException" }
    }

    /// A `_TemplateModelException` (what FreeMarker's own built-in methods throw).
    pub fn core(message: impl Into<String>) -> ModelError {
        ModelError { message: message.into(), class: "freemarker.core._TemplateModelException" }
    }

    /// An unchecked Java exception (`java.lang.IllegalArgumentException`, ...) thrown by a method. It is not a
    /// `TemplateException`: it leaves `Template.process` as it was thrown, without an FTL stack trace, and `#attempt`
    /// doesn't catch it (`Expression.eval` rethrows it, `wrap_unchecked_exceptions` being false).
    pub fn unchecked(class: &'static str, message: impl Into<String>) -> ModelError {
        ModelError { message: message.into(), class }
    }

    /// Whether this is an [unchecked](ModelError::unchecked) exception: a class outside FreeMarker's.
    pub fn is_unchecked(&self) -> bool {
        !self.class.starts_with("freemarker.")
    }
}

pub type ModelResult<T> = Result<T, ModelError>;

/// A Java exception thrown by a java-compat-rs method (`java.util.regex`'s `IllegalArgumentException`, ...): unchecked.
impl From<java_compat::lang::JError> for ModelError {
    fn from(e: java_compat::lang::JError) -> ModelError {
        let class: &'static str = match e.class.as_str() {
            "java.lang.IllegalArgumentException" => "java.lang.IllegalArgumentException",
            "java.lang.IndexOutOfBoundsException" => "java.lang.IndexOutOfBoundsException",
            "java.lang.StackOverflowError" => "java.lang.StackOverflowError",
            "java.util.regex.PatternSyntaxException" => "java.util.regex.PatternSyntaxException",
            other => Box::leak(other.to_string().into_boxed_str()),
        };
        ModelError::unchecked(class, e.message.unwrap_or_default())
    }
}

/// `TemplateDateModel`'s date types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DateType {
    Unknown,
    Time,
    Date,
    DateTime,
}

/// A value of the data model. Every facet defaults to "not implemented".
pub trait TemplateModel {
    /// The Java class of the model, as error messages name it (`freemarker.template.SimpleScalar`, ...).
    fn class_name(&self) -> &str;

    /// For a model wrapping a Java object (`WrapperTemplateModel`): that object's class, which error messages show as
    /// "`<class>` wrapped into `<model class>`".
    fn wrapped_class_name(&self) -> Option<&str> {
        None
    }

    /// `ClassUtil.getPrimaryTemplateModelInterface`: the type name shown first in "has evaluated to ..." (for bean
    /// models; `"sequence"`, `"extended_hash"`, `"string"`, ...).
    fn primary_type_name(&self) -> Option<&str> {
        None
    }

    /// `TemplateScalarModel`.
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        None
    }
    /// `TemplateNumberModel`.
    fn as_number(&self) -> Option<&dyn NumberModel> {
        None
    }
    /// `TemplateBooleanModel`.
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        None
    }
    /// `TemplateDateModel`.
    fn as_date(&self) -> Option<&dyn DateModel> {
        None
    }
    /// `TemplateSequenceModel`.
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        None
    }
    /// `TemplateCollectionModel` (`ex`: `TemplateCollectionModelEx`).
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        None
    }
    /// `TemplateHashModel` (and `TemplateHashModelEx` when [`HashModel::keys`] answers).
    fn as_hash(&self) -> Option<&dyn HashModel> {
        None
    }
    /// `TemplateMethodModel` / `TemplateMethodModelEx`.
    fn as_method(&self) -> Option<&dyn MethodModel> {
        None
    }
    /// `TemplateDirectiveModel`.
    fn as_directive(&self) -> Option<&dyn crate::engine::DirectiveModel> {
        None
    }
    /// `TemplateTransformModel`.
    fn as_transform(&self) -> Option<&dyn crate::engine::TransformModel> {
        None
    }
    /// `TemplateMarkupOutputModel`.
    fn as_markup(&self) -> Option<&MarkupOutput> {
        None
    }
    /// `TemplateNodeModel`.
    fn as_node(&self) -> Option<&dyn NodeModel> {
        None
    }
    /// For the engine's own models (macros, namespaces, built-in method objects).
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
    /// `AdapterTemplateModel.getAdaptedObject(TimeZone.class)`, for a model that adapts a `java.util.TimeZone`
    /// (what `?iso(zone)` accepts besides a zone name).
    fn adapted_time_zone(&self) -> Option<java_compat::util::TimeZone> {
        None
    }
    /// `_UnexpectedTypeErrorExplainerTemplateModel.explainTypeError`: a tip for the error of using this value where
    /// another type was expected.
    fn explain_type_error(&self) -> Option<String> {
        None
    }
    /// `BeanModel.getAsClassicCompatibleString()` for a model that is a `BeanModel` (what `BeansWrapper` makes): the
    /// wrapped object's `toString()` ("null" for null), which classic-compatible mode prints. `None`: not a
    /// `BeanModel`.
    fn bean_classic_string(&self) -> Option<String> {
        None
    }
    /// `BeanModel.isEmpty()`, for a model that wraps a Java bean (`?has_content` asks it first).
    fn bean_is_empty(&self) -> Option<ModelResult<bool>> {
        None
    }
    /// `AdapterTemplateModel.getAdaptedObject(hint)`, for a model that is one (what `BeansWrapper.tryUnwrapTo` tries
    /// first). `None`: not an `AdapterTemplateModel`.
    fn adapted_object(&self, _hint: &crate::beans::JClass) -> Option<crate::beans::JavaValue> {
        None
    }
    /// `WrapperTemplateModel.getWrappedObject()`, for a model that is one (tried after the adapter).
    /// `None`: not a `WrapperTemplateModel`.
    fn wrapped_object(&self) -> Option<crate::beans::JavaValue> {
        None
    }
}

pub trait ScalarModel {
    /// `getAsString()`; `None` is a stored `null`.
    fn get_as_string(&self) -> ModelResult<Option<String>>;
}

pub trait NumberModel {
    fn get_as_number(&self) -> ModelResult<Number>;
}

pub trait BooleanModel {
    fn get_as_boolean(&self) -> ModelResult<bool>;
}

pub trait DateModel {
    /// Milliseconds since the epoch.
    fn get_as_millis(&self) -> ModelResult<i64>;
    fn date_type(&self) -> DateType;
    /// The class of the `java.util.Date` that `getAsDate()` returns; it decides whether the
    /// `sql_date_and_time_time_zone` setting applies.
    fn date_class(&self) -> DateClass {
        DateClass::UtilDate
    }
}

/// The class of a date value: `java.util.Date` or one of its `java.sql` subclasses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateClass {
    UtilDate,
    SqlDate,
    SqlTime,
    SqlTimestamp,
}

impl DateClass {
    pub fn java_name(self) -> &'static str {
        match self {
            DateClass::UtilDate => "java.util.Date",
            DateClass::SqlDate => "java.sql.Date",
            DateClass::SqlTime => "java.sql.Time",
            DateClass::SqlTimestamp => "java.sql.Timestamp",
        }
    }

    /// `Environment.isSQLDateOrTimeClass`.
    pub fn is_sql_date_or_time(self) -> bool {
        matches!(self, DateClass::SqlDate | DateClass::SqlTime)
    }
}

/// `SimpleDate`: a `java.util.Date` (or `java.sql` subclass, `class`) with its date type.
#[derive(Debug, Clone, Copy)]
pub struct SimpleDate {
    pub millis: i64,
    pub date_type: DateType,
    pub class: DateClass,
}

impl SimpleDate {
    /// `new SimpleDate(new Date(millis), dateType)`.
    pub fn model(millis: i64, date_type: DateType) -> Model {
        Rc::new(SimpleDate { millis, date_type, class: DateClass::UtilDate })
    }

    /// A date of the given class as `DefaultObjectWrapper` wraps it: `java.util.Date` of unknown type,
    /// `java.sql.Date` as date-only, `java.sql.Time` as time, `java.sql.Timestamp` as date-time.
    pub fn wrap(millis: i64, class: DateClass) -> Model {
        let date_type = match class {
            DateClass::UtilDate => DateType::Unknown,
            DateClass::SqlDate => DateType::Date,
            DateClass::SqlTime => DateType::Time,
            DateClass::SqlTimestamp => DateType::DateTime,
        };
        Rc::new(SimpleDate { millis, date_type, class })
    }
}

impl TemplateModel for SimpleDate {
    fn class_name(&self) -> &str {
        "freemarker.template.SimpleDate"
    }
    fn as_date(&self) -> Option<&dyn DateModel> {
        Some(self)
    }
}

impl DateModel for SimpleDate {
    fn get_as_millis(&self) -> ModelResult<i64> {
        Ok(self.millis)
    }
    fn date_type(&self) -> DateType {
        self.date_type
    }
    fn date_class(&self) -> DateClass {
        self.class
    }
}

pub trait SequenceModel {
    fn size(&self) -> ModelResult<usize>;
    fn get(&self, index: usize) -> ModelResult<Option<Model>>;
}

pub trait CollectionModel {
    /// The items in iteration order.
    fn items(&self) -> ModelResult<Vec<Option<Model>>>;
    /// `TemplateCollectionModelEx.size()` / `isEmpty()`, if it is one.
    fn size(&self) -> Option<ModelResult<usize>> {
        None
    }
    /// `!iterator().hasNext()`: what `?has_content` asks (`Expression.isEmpty`), which needn't fetch an item.
    fn has_no_next(&self) -> ModelResult<bool> {
        Ok(self.items()?.is_empty())
    }
}

pub trait HashModel {
    fn get(&self, key: &str) -> ModelResult<Option<Model>>;
    fn is_empty(&self) -> ModelResult<bool>;
    /// `TemplateHashModelEx.keys()`; `None` if this is only a `TemplateHashModel`.
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        None
    }
    /// `TemplateHashModelEx.keys()` as `?keys` lists it, where a key can be `null` (a Java map's); defaults to
    /// [`keys`](HashModel::keys).
    fn nullable_keys(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        self.keys().map(|r| r.map(|ks| ks.into_iter().map(Some).collect()))
    }
    /// `TemplateHashModelEx.values()`.
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        None
    }
    /// `TemplateHashModelEx.size()`.
    fn size(&self) -> Option<ModelResult<usize>> {
        None
    }
    /// `TemplateHashModelEx2.keyValuePairIterator()`, if this is one: the entries in iteration order, keys as models
    /// (a Java map's keys need not be strings, and can be `null`). `#list` with key and value variables uses it
    /// instead of [`keys`](HashModel::keys) and [`get`](HashModel::get).
    fn key_value_pairs(&self) -> Option<ModelResult<Vec<(Option<Model>, Option<Model>)>>> {
        None
    }
}

/// `TemplateNodeModel`.
pub trait NodeModel {
    fn node_name(&self) -> ModelResult<String>;
    fn node_type(&self) -> ModelResult<String>;
    /// `getNodeNamespace()`; `None` is `null`.
    fn node_namespace(&self) -> ModelResult<Option<String>>;
    fn parent_node(&self) -> ModelResult<Option<Model>>;
    /// `getChildNodes()`; `None` is `null`.
    fn child_nodes(&self) -> ModelResult<Option<Model>>;
}

/// An argument of a method call.
pub type Args = Vec<Option<Model>>;

pub trait MethodModel {
    /// `TemplateMethodModelEx.exec` (the arguments as models). A plain `TemplateMethodModel` gets them as strings
    /// (see [`MethodModel::wants_strings`]) wrapped in [`SimpleScalar`]s.
    fn exec(&self, args: Args) -> ModelResult<Option<Model>>;
    /// `true` for a `TemplateMethodModel` that is not a `TemplateMethodModelEx`.
    fn wants_strings(&self) -> bool {
        false
    }
}

/// `TemplateMarkupOutputModel`: text in a markup output format, kept as plain text, markup, or both.
#[derive(Debug, Clone)]
pub struct MarkupOutput {
    pub format: OutputFormat,
    pub plain: Option<String>,
    pub markup: RefCell<Option<String>>,
}

impl MarkupOutput {
    /// `new Template...OutputModel(plainTextContent, markupContent)`.
    pub fn new(format: OutputFormat, plain: Option<String>, markup: Option<String>) -> MarkupOutput {
        MarkupOutput { format, plain, markup: RefCell::new(markup) }
    }

    pub fn from_markup(format: OutputFormat, markup: String) -> MarkupOutput {
        MarkupOutput { format, plain: None, markup: RefCell::new(Some(markup)) }
    }

    pub fn from_plain(format: OutputFormat, plain: String) -> MarkupOutput {
        MarkupOutput { format, plain: Some(plain), markup: RefCell::new(None) }
    }

    /// `getPlainTextContent()`.
    pub fn plain_text_content(&self) -> Option<String> {
        self.plain.clone()
    }

    /// `getMarkupContent()`: the markup if it was given or has been calculated (by [`MarkupOutput::markup`]).
    pub fn markup_content(&self) -> Option<String> {
        self.markup.borrow().clone()
    }

    /// `getMarkupString`.
    pub fn markup(&self) -> String {
        if let Some(m) = self.markup.borrow().as_ref() {
            return m.clone();
        }
        let m = escape(&self.format, self.plain.as_deref().unwrap_or(""));
        *self.markup.borrow_mut() = Some(m.clone());
        m
    }

    /// `isEmpty`.
    pub fn is_empty(&self) -> bool {
        match &self.plain {
            Some(p) => p.is_empty(),
            None => self.markup.borrow().as_deref().unwrap_or("").is_empty(),
        }
    }

    pub fn class_name(&self) -> &'static str {
        match &self.format {
            OutputFormat::Html => "freemarker.core.TemplateHTMLOutputModel",
            OutputFormat::Xhtml => "freemarker.core.TemplateXHTMLOutputModel",
            OutputFormat::Xml => "freemarker.core.TemplateXMLOutputModel",
            OutputFormat::Rtf => "freemarker.core.TemplateRTFOutputModel",
            _ => "freemarker.core.TemplateCombinedMarkupOutputModel",
        }
    }
}

impl TemplateModel for MarkupOutput {
    fn class_name(&self) -> &str {
        MarkupOutput::class_name(self)
    }
    fn as_markup(&self) -> Option<&MarkupOutput> {
        Some(self)
    }
}

/// `MarkupOutputFormat`'s operations on markup output values (`CommonMarkupOutputFormat` and its standard
/// subclasses, `CombinedMarkupOutputFormat`). Meaningful for markup formats only ([`OutputFormat::is_markup`]).
impl OutputFormat {
    /// `fromPlainTextByEscaping`: the value keeps the plain text; the markup is calculated when needed.
    pub fn from_plain_text_by_escaping(&self, text_to_esc: &str) -> MarkupOutput {
        MarkupOutput::new(self.clone(), Some(text_to_esc.to_string()), None)
    }

    /// `fromMarkup`.
    pub fn from_markup(&self, markup_text: &str) -> MarkupOutput {
        MarkupOutput::new(self.clone(), None, Some(markup_text.to_string()))
    }

    /// `output(MO, Writer)`: the markup if the value has it, else its plain text escaped.
    pub fn output_markup(&self, mo: &MarkupOutput, out: &mut String) {
        match mo.markup_content() {
            Some(mc) => out.push_str(&mc),
            None => self.output(mo.plain.as_deref().unwrap_or(""), out),
        }
    }

    /// `output(String, Writer)`: the text escaped.
    pub fn output(&self, text_to_esc: &str, out: &mut String) {
        out.push_str(&self.escape_plain_text(text_to_esc));
    }

    /// `getSourcePlainText`.
    pub fn source_plain_text(&self, mo: &MarkupOutput) -> Option<String> {
        mo.plain_text_content()
    }

    /// `getMarkupString`: calculates (and keeps in the value) the markup if the value only has plain text.
    pub fn markup_string(&self, mo: &MarkupOutput) -> String {
        mo.markup()
    }

    /// `CommonMarkupOutputFormat.concat`.
    pub fn concat(&self, mo1: &MarkupOutput, mo2: &MarkupOutput) -> MarkupOutput {
        let (pc1, mc1) = (mo1.plain_text_content(), mo1.markup_content());
        let (pc2, mc2) = (mo2.plain_text_content(), mo2.markup_content());
        let pc3 = match (&pc1, &pc2) {
            (Some(a), Some(b)) => Some(format!("{a}{b}")),
            _ => None,
        };
        let mc3 = match (&mc1, &mc2) {
            (Some(a), Some(b)) => Some(format!("{a}{b}")),
            _ => None,
        };
        if pc3.is_some() || mc3.is_some() {
            return MarkupOutput::new(self.clone(), pc3, mc3);
        }
        if pc1.is_some() {
            MarkupOutput::new(self.clone(), None, Some(self.markup_string(mo1) + mc2.as_deref().unwrap_or("")))
        } else {
            MarkupOutput::new(self.clone(), None, Some(mc1.unwrap_or_default() + &self.markup_string(mo2)))
        }
    }

    /// `escapePlainText`.
    pub fn escape_plain_text(&self, plain_text_content: &str) -> String {
        escape(self, plain_text_content)
    }

    /// `isLegacyBuiltInBypassed`: whether `?html`, `?xhtml`, `?xml` or `?rtf` (`builtin_name`) returns a markup
    /// output value of this format as it is.
    pub fn is_legacy_builtin_bypassed(&self, builtin_name: &str) -> bool {
        match self {
            OutputFormat::Html | OutputFormat::Xhtml => matches!(builtin_name, "html" | "xml" | "xhtml"),
            OutputFormat::Xml => builtin_name == "xml",
            OutputFormat::Rtf => builtin_name == "rtf",
            OutputFormat::Combined { outer, .. } => outer.is_legacy_builtin_bypassed(builtin_name),
            _ => false,
        }
    }

    /// `CommonMarkupOutputFormat.isEmpty`.
    pub fn is_empty(&self, mo: &MarkupOutput) -> bool {
        mo.is_empty()
    }
}

/// `EvalUtil.concatMarkupOutputs`: values of different formats meet in the left one's format if the right one has
/// its plain text, else in the right one's if the left one has; otherwise the error message (`Err`) says that
/// conversion wasn't possible.
pub fn concat_markup_outputs(left: &MarkupOutput, right: &MarkupOutput) -> Result<MarkupOutput, String> {
    let (lf, rf) = (&left.format, &right.format);
    if lf == rf {
        return Ok(lf.concat(left, right));
    }
    if let Some(rpt) = rf.source_plain_text(right) {
        Ok(lf.concat(left, &lf.from_plain_text_by_escaping(&rpt)))
    } else if let Some(lpt) = lf.source_plain_text(left) {
        Ok(rf.concat(&rf.from_plain_text_by_escaping(&lpt), right))
    } else {
        Err(format!(
            "Concatenation left hand operand is in {lf} format, while the right hand operand is in {rf} format. \
             Conversion to common format wasn't possible."
        ))
    }
}

/// `MarkupOutputFormat.escapePlainText` of the standard markup formats.
pub fn escape(format: &OutputFormat, s: &str) -> String {
    match format {
        OutputFormat::Html | OutputFormat::Xhtml => crate::string_util::xhtml_enc(s),
        OutputFormat::Xml => crate::string_util::xml_enc(s),
        OutputFormat::Rtf => crate::string_util::rtf_enc(s),
        OutputFormat::Combined { outer, inner, .. } => escape(outer, &escape(inner, s)),
        _ => s.to_string(),
    }
}

/// `SimpleScalar`.
#[derive(Debug, Clone)]
pub struct SimpleScalar(pub Option<String>);

impl SimpleScalar {
    pub fn model(s: impl Into<String>) -> Model {
        Rc::new(SimpleScalar(Some(s.into())))
    }
}

impl TemplateModel for SimpleScalar {
    fn class_name(&self) -> &str {
        "freemarker.template.SimpleScalar"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}

impl ScalarModel for SimpleScalar {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(self.0.clone())
    }
}

/// `SimpleNumber`.
#[derive(Debug, Clone)]
pub struct SimpleNumber(pub Number);

impl SimpleNumber {
    pub fn model(n: impl Into<Number>) -> Model {
        Rc::new(SimpleNumber(n.into()))
    }
}

impl TemplateModel for SimpleNumber {
    fn class_name(&self) -> &str {
        "freemarker.template.SimpleNumber"
    }
    fn as_number(&self) -> Option<&dyn NumberModel> {
        Some(self)
    }
}

impl NumberModel for SimpleNumber {
    fn get_as_number(&self) -> ModelResult<Number> {
        Ok(self.0.clone())
    }
}

/// `TemplateBooleanModel.TRUE` / `FALSE`.
#[derive(Debug, Clone, Copy)]
pub struct BooleanValue(pub bool);

thread_local! {
    static TRUE: Model = Rc::new(BooleanValue(true));
    static FALSE: Model = Rc::new(BooleanValue(false));
}

impl BooleanValue {
    pub fn model(b: bool) -> Model {
        if b { TRUE.with(Rc::clone) } else { FALSE.with(Rc::clone) }
    }
}

impl TemplateModel for BooleanValue {
    fn class_name(&self) -> &str {
        if self.0 {
            "freemarker.template.TrueTemplateBooleanModel"
        } else {
            "freemarker.template.FalseTemplateBooleanModel"
        }
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
}

impl BooleanModel for BooleanValue {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(self.0)
    }
}

/// `SimpleSequence` (also used, with another class name, for the engine's own sequences).
pub struct SimpleSequence {
    pub items: RefCell<Vec<Option<Model>>>,
    pub class: &'static str,
}

impl SimpleSequence {
    pub fn new(items: Vec<Option<Model>>) -> SimpleSequence {
        SimpleSequence { items: RefCell::new(items), class: "freemarker.template.SimpleSequence" }
    }

    pub fn model(items: Vec<Option<Model>>) -> Model {
        Rc::new(SimpleSequence::new(items))
    }

    pub fn with_class(items: Vec<Option<Model>>, class: &'static str) -> Model {
        Rc::new(SimpleSequence { items: RefCell::new(items), class })
    }
}

impl TemplateModel for SimpleSequence {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
}

impl SequenceModel for SimpleSequence {
    fn size(&self) -> ModelResult<usize> {
        Ok(self.items.borrow().len())
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        Ok(self.items.borrow().get(index).cloned().flatten())
    }
}

/// `SimpleHash` (`TemplateHashModelEx`), with insertion order kept; a key can hold `null`.
pub struct SimpleHash {
    pub map: RefCell<IndexMap<String, Option<Model>>>,
    pub class: &'static str,
}

impl SimpleHash {
    pub fn new() -> SimpleHash {
        SimpleHash { map: RefCell::new(IndexMap::new()), class: "freemarker.template.SimpleHash" }
    }

    pub fn from_entries(entries: impl IntoIterator<Item = (String, Model)>) -> SimpleHash {
        SimpleHash {
            map: RefCell::new(entries.into_iter().map(|(k, v)| (k, Some(v))).collect()),
            class: "freemarker.template.SimpleHash",
        }
    }

    pub fn put(&self, key: &str, value: Model) {
        self.map.borrow_mut().insert(key.to_string(), Some(value));
    }

    pub fn put_null(&self, key: &str) {
        self.map.borrow_mut().insert(key.to_string(), None);
    }

    pub fn remove(&self, key: &str) {
        self.map.borrow_mut().shift_remove(key);
    }
}

impl Default for SimpleHash {
    fn default() -> SimpleHash {
        SimpleHash::new()
    }
}

impl TemplateModel for SimpleHash {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for SimpleHash {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(self.map.borrow().get(key).cloned().flatten())
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.map.borrow().is_empty())
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(self.map.borrow().keys().map(|k| SimpleScalar::model(k.clone())).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(self.map.borrow().values().cloned().collect()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.map.borrow().len()))
    }
}

/// A method implemented by a Rust closure (`TemplateMethodModelEx`).
pub struct FnMethod {
    pub class: &'static str,
    #[allow(clippy::type_complexity)]
    pub f: Box<dyn Fn(Args) -> ModelResult<Option<Model>>>,
}

impl FnMethod {
    pub fn model(f: impl Fn(Args) -> ModelResult<Option<Model>> + 'static) -> Model {
        Rc::new(FnMethod { class: "freemarker.template.TemplateMethodModelEx", f: Box::new(f) })
    }
}

impl TemplateModel for FnMethod {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for FnMethod {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        (self.f)(args)
    }
}

/// `ClassUtil.getShortClassName(class, true)`.
pub fn short_class_name(cn: &str) -> String {
    if let Some(rest) = cn.strip_prefix("java.lang.").or_else(|| cn.strip_prefix("java.util.")) {
        return rest.to_string();
    }
    for (prefix, short) in [
        ("freemarker.template.", "f.t."),
        ("freemarker.ext.beans.", "f.e.b."),
        ("freemarker.core.", "f.c."),
        ("freemarker.ext.", "f.e."),
        ("freemarker.", "f."),
    ] {
        if let Some(rest) = cn.strip_prefix(prefix) {
            return format!("{short}{rest}");
        }
    }
    cn.to_string()
}

/// The type names `ClassUtil.getFTLTypeDescription` lists for a model, in its order, without the class part.
pub fn ftl_type_names(m: &dyn TemplateModel) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    };
    if let Some(p) = m.primary_type_name() {
        add(p);
    }
    if let Some(mac) = m.as_any().and_then(|a| a.downcast_ref::<crate::engine::MacroModel>()) {
        add(if mac.is_function() { "function" } else { "macro" });
    }
    let before = names.len();
    let mut add = |n: &str| {
        if !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    };
    if m.as_node().is_some() {
        add("node");
    }
    if m.as_directive().is_some() {
        add("directive");
    } else if m.as_transform().is_some() {
        add("transform");
    }
    if m.as_sequence().is_some() {
        add("sequence");
    } else if let Some(c) = m.as_collection() {
        add(if c.size().is_some() { "extended_collection" } else { "collection" });
    }
    if m.as_method().is_some() {
        add("method");
    }
    if m.as_any().is_some_and(|a| a.is::<crate::engine::Namespace>()) {
        add("namespace");
    } else if let Some(h) = m.as_hash() {
        add(if h.keys().is_some() { "extended_hash" } else { "hash" });
    }
    if m.as_number().is_some() {
        add("number");
    }
    if m.as_date().is_some() {
        add("date_or_time_or_datetime");
    }
    if m.as_boolean().is_some() {
        add("boolean");
    }
    if m.as_scalar().is_some() {
        add("string");
    }
    if m.as_markup().is_some() {
        add("markup_output");
    }
    if names.len() == before {
        names.push("misc_template_model".to_string());
    }
    names
}

/// `ClassUtil.getFTLTypeDescription`.
pub fn ftl_type_description(m: Option<&dyn TemplateModel>) -> String {
    let Some(m) = m else { return "Null".into() };
    let mut s = ftl_type_names(m).join("+");
    s.push_str(" (");
    // getUnwrappedClass: a WrapperTemplateModel's wrapped object, else an AdapterTemplateModel's adapted object.
    let unwrapped = m.wrapped_class_name().map(str::to_string).or_else(|| {
        m.wrapped_object()
            .or_else(|| m.adapted_object(&crate::beans::JClass::Object))
            .filter(|v| !v.is_null())
            .map(|v| v.class().name())
    });
    match unwrapped {
        Some(w) => {
            s.push_str(&short_class_name(&w));
            s.push_str(" wrapped into ");
        }
        None => s.push_str("wrapper: "),
    }
    s.push_str(&short_class_name(m.class_name()));
    s.push(')');
    s
}
