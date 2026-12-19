//! Ports of the template-suite test models `TemplateTestCase.setUp` puts into the data model
//! (`freemarker.test.templatesuite.models.*` and TemplateTestCase's nested classes), with the observable behaviour of
//! the Java originals: plain `TemplateModel` implementations as they are, Java objects as `DefaultObjectWrapper` 2.3.0
//! wraps them, through `freemarker::beans` (their methods with their Java signatures, in declaration order; the Java
//! bodies ported as they are).

use std::rc::Rc;

use freemarker::ast::ftl_string_literal_enc;
use freemarker::beans::{self, Bean, BeanModel, JClass, JavaMapHash, JavaMethod, JavaValue, java_to_string};
use freemarker::engine::Configuration;
use freemarker::model::*;
use freemarker::number::Number;

const MODELS: &str = "freemarker.test.templatesuite.models.";

fn int(v: i32) -> JavaValue {
    JavaValue::Number(Number::Int(v))
}

fn string(s: impl Into<String>) -> JavaValue {
    JavaValue::String(s.into())
}

fn npe() -> ModelError {
    ModelError::unchecked("java.lang.NullPointerException", "")
}

/// The `int`s (or `Integer`s, `None` for `null`) of an array argument; iterating a `null` array throws.
fn int_items(v: &JavaValue) -> ModelResult<Vec<Option<i32>>> {
    let JavaValue::Array(_, items) = v else { return Err(npe()) };
    Ok(items
        .iter()
        .map(|x| match x {
            JavaValue::Null => None,
            JavaValue::Number(Number::Int(i)) => Some(*i),
            _ => panic!("not an int"),
        })
        .collect())
}

fn int_arg(v: &JavaValue) -> i32 {
    match v {
        JavaValue::Number(Number::Int(i)) => *i,
        _ => panic!("not an int"),
    }
}

/// An object's `Object.toString()` (its identity hash code isn't reproduced; no template of the suite prints it).
fn object_to_string(class: &str) -> String {
    format!("{class}@0")
}

/// `VarArgTestModel`.
pub fn var_arg_test_model() -> Model {
    use JClass::*;
    let class = format!("{MODELS}VarArgTestModel");
    Bean::new(&class, object_to_string(&class))
        .method("bar", &[JClass::array_of(Integer)], true, PrimInt, |a| {
            let mut sum: i32 = 0;
            for x in int_items(&a[0])?.into_iter().flatten() {
                sum = sum.wrapping_mul(100).wrapping_add(x);
            }
            Ok(int(sum))
        })
        .method("bar2", &[PrimInt, JClass::array_of(PrimInt)], true, PrimInt, |a| {
            let first = int_arg(&a[0]);
            let mut sum: i32 = 0;
            for x in int_items(&a[1])?.into_iter().flatten() {
                sum = sum.wrapping_mul(100).wrapping_add(x);
            }
            Ok(int(-(sum.wrapping_mul(100).wrapping_add(first))))
        })
        .method("overloaded", &[PrimInt, PrimInt], false, PrimInt, |a| {
            Ok(int(int_arg(&a[0]).wrapping_mul(100).wrapping_add(int_arg(&a[1]))))
        })
        .method("overloaded", &[JClass::array_of(PrimInt)], true, PrimInt, |a| {
            let mut sum: i32 = 0;
            for x in int_items(&a[0])?.into_iter().flatten() {
                sum = sum.wrapping_mul(100).wrapping_add(x);
            }
            Ok(int(-sum))
        })
        .method("noVarArgs", &[String, PrimBoolean, PrimInt, Date], false, String, |a| {
            let JavaValue::Date(millis, _) = &a[3] else { panic!("not a Date") };
            Ok(string(format!(
                "{}, {}, {}, {millis}",
                java_to_string(&a[0])?,
                java_to_string(&a[1])?,
                java_to_string(&a[2])?
            )))
        })
        .model()
}

/// `OverloadedMethods.valueToStr`.
fn value_to_str(v: &JavaValue) -> ModelResult<String> {
    Ok(match v {
        JavaValue::Null => "null".into(),
        JavaValue::Char(_) => format!("'{}'", ftl_string_literal_enc(&java_to_string(v)?, '\0')),
        JavaValue::String(s) => format!("\"{}\"", ftl_string_literal_enc(s, '\0')),
        JavaValue::Array(..) => panic!("valueToStr of an array is not modelled"),
        _ => {
            if let Some(entries) = v.entries()? {
                let mut parts = Vec::new();
                for (k, val) in &entries {
                    parts.push(format!("{}: {}", value_to_str(k)?, value_to_str(val)?));
                }
                format!("{{{}}}", parts.join(", "))
            } else if let Some(items) = v.items()? {
                let prefix = if matches!(v, JavaValue::Set(_) | JavaValue::SetAdapter(_)) { "set" } else { "" };
                let parts: Vec<String> = items.iter().map(java_to_string).collect::<ModelResult<_>>()?;
                format!("{prefix}[{}]", parts.join(", "))
            } else {
                java_to_string(v)?
            }
        }
    })
}

/// `OverloadedMethods.methodCallToStr(methodName, Object... args)`.
fn method_call_to_str(name: &str, args: &[JavaValue]) -> ModelResult<JavaValue> {
    let parts: Vec<String> = args.iter().map(value_to_str).collect::<ModelResult<_>>()?;
    Ok(string(format!("{name}({})", parts.join(", "))))
}

/// `OverloadedMethods`: each method returns its own signature and the arguments it got.
pub fn overloaded_methods() -> Model {
    use JClass::*;
    let class = format!("{MODELS}OverloadedMethods");
    let objects = || JClass::array_of(Object);
    // A method whose body is `methodCallToStr("<label>", a1, ...)`.
    let fixed = |b: Bean, name: &str, label: &'static str, params: &[JClass]| {
        b.method(name, params, false, JClass::String, move |a| method_call_to_str(label, a))
    };
    // `methodCallToStr("<label>", a1)` with `Object... a1`: the array is the varargs array itself.
    let spread = |b: Bean, name: &str, label: &'static str| {
        b.method(name, &[objects()], true, JClass::String, move |a| {
            let JavaValue::Array(_, items) = &a[0] else { panic!("not an array") };
            method_call_to_str(label, items)
        })
    };
    let mut b = Bean::new(&class, object_to_string(&class));
    b = fixed(b, "oneArg", "oneArg<Object>", &[Object]);
    b = fixed(b, "oneArg", "oneArg<String>", &[String]);
    b = fixed(b, "oneArg", "oneArg<Boolean>", &[Boolean]);
    b = fixed(b, "oneArg", "oneArg<boolean>", &[PrimBoolean]);
    b = fixed(b, "oneArg", "oneArg<List>", &[List]);
    b = fixed(b, "oneArg", "oneArg<Map>", &[Map]);
    b = fixed(b, "oneArg2", "oneArg2<Map>", &[Map]);
    b = fixed(b, "oneArg2", "oneArg2<List>", &[List]);
    b = fixed(b, "oneArg3", "oneArg3<List, List>", &[List, List]);
    b = fixed(b, "oneArg3", "oneArg3<List>", &[List]);
    b = fixed(b, "oneArg4", "oneArg4<Integer>", &[Integer]);
    b = fixed(b, "oneArg4", "oneArg4<int>", &[PrimInt]);
    b = fixed(b, "notOverloaded", "notOverloaded<List>", &[List]);
    b = fixed(b, "varargsIssue1", "varargsIssue1<Map, List>", &[Map, List]);
    b = spread(b, "varargsIssue1", "varargsIssue1<Object...>");
    b = fixed(b, "varargsIssue2", "varargsIssue2<String, List>", &[String, List]);
    b = fixed(b, "varargsIssue2", "varargsIssue2<String, Map>", &[String, Map]);
    b = spread(b, "varargsIssue2", "varargsIssue2<Object...>");
    b = fixed(b, "numberIssue1", "numberIssue1<int>", &[PrimInt]);
    b = fixed(b, "numberIssue1", "numberIssue1<float>", &[PrimFloat]);
    b = fixed(b, "numberIssue2", "numberIssue2<int>", &[PrimInt]);
    b = fixed(b, "numberIssue2", "numberIssue2<BigDecimal>", &[BigDecimal]);
    b = fixed(b, "numberIssue3", "numberIssue3<int>", &[PrimInt]);
    b = fixed(b, "numberIssue3", "numberIssue3<double>", &[PrimDouble]);
    b.model()
}

/// An object that is a `TemplateScalarModel` (what `OverloadedConstructor` creates).
struct ScalarObject(&'static str, String);
impl TemplateModel for ScalarObject {
    fn class_name(&self) -> &str {
        self.0
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl ScalarModel for ScalarObject {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(self.1.clone()))
    }
}

/// `OverloadedConstructor`'s constructors (`int`, `String`, `CharSequence`): `?new` makes it.
fn overloaded_constructor() -> Vec<JavaMethod> {
    const CLASS: &str = "freemarker.test.templatesuite.models.OverloadedConstructor";
    let made = |s: String| Ok(JavaValue::Model(Rc::new(ScalarObject(CLASS, s))));
    vec![
        beans::constructor(CLASS, &[JClass::PrimInt], false, move |a| made(format!("int {}", java_to_string(&a[0])?))),
        beans::constructor(CLASS, &[JClass::String], false, move |a| {
            made(format!("String {}", java_to_string(&a[0])?))
        }),
        beans::constructor(CLASS, &[JClass::CharSequence], false, move |a| {
            made(format!("CharSequence {}", java_to_string(&a[0])?))
        }),
    ]
}

/// Registers the classes the suite's templates instantiate with `?new` (besides `test_models::register`'s).
pub fn register(cfg: &mut Configuration) {
    cfg.classes.insert(
        format!("{MODELS}SimpleTestMethod"),
        Rc::new(|args: Args| {
            freemarker::engine::utility::check_no_args("freemarker.test.templatesuite.models.SimpleTestMethod", &args)?;
            Ok(Rc::new(SimpleTestMethod) as Model)
        }),
    );
    let name = format!("{MODELS}OverloadedConstructor");
    let ctors = overloaded_constructor();
    let class = name.clone();
    cfg.classes.insert(
        name,
        Rc::new(move |args: Args| Ok(beans::new_instance(&class, &ctors, &args)?.expect("a constructed object"))),
    );
}

/// The `Map` `Listables.getHashEx2s` wraps on various ways.
fn hash_ex2_entries() -> Vec<(JavaValue, JavaValue)> {
    vec![
        (string("k1"), string("v1")),
        (int(2), string("v2")),
        (string("k3"), string("v3")),
        (JavaValue::Null, string("v4")),
        (JavaValue::Boolean(true), string("v5")),
        (JavaValue::Boolean(false), JavaValue::Null),
    ]
}

/// `Listables.getMapsWrappedAsEx2`: the map as `DefaultObjectWrapper` 2.3.0 wraps it (a `SimpleHash`), as
/// `DefaultObjectWrapper` 2.3.24 does (a `DefaultMapAdapter`), and as a `BeansWrapper` 2.3.24 with
/// `simpleMapWrapper` does (a `SimpleMapModel`). For the maps used here the three answer alike: each lists its
/// entries as `TemplateHashModelEx2` key-value pairs, keys and values wrapped (`null` as missing).
fn maps_wrapped_as_ex2(entries: Vec<(JavaValue, JavaValue)>) -> Vec<JavaValue> {
    vec![
        JavaValue::Model(Rc::new(JavaMapHash::new(entries.clone(), false))),
        JavaValue::Model(Rc::new(JavaMapHash::with_class(
            entries.clone(),
            false,
            "freemarker.template.DefaultMapAdapter",
        ))),
        JavaValue::Model(Rc::new(JavaMapHash::with_class(entries, false, "freemarker.ext.beans.SimpleMapModel"))),
    ]
}

/// `Listables.NonEx2MapAdapter` over `ImmutableMap.of("k1", 11, "k2", 22)`: a `TemplateHashModelEx` that is not
/// `TemplateHashModelEx2`.
struct NonEx2MapAdapter(Vec<(&'static str, i32)>);
impl TemplateModel for NonEx2MapAdapter {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.Listables$NonEx2MapAdapter"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl HashModel for NonEx2MapAdapter {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| SimpleNumber::model(*v)))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.0.is_empty())
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(self.0.iter().map(|(k, _)| SimpleScalar::model(*k)).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(self.0.iter().map(|(_, v)| Some(SimpleNumber::model(*v))).collect()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.0.len()))
    }
}

/// `Listables`: lists, sets, iterators and maps, as its getters return them.
pub fn listables() -> Model {
    let class = format!("{MODELS}Listables");
    let list = || JavaValue::List(vec![int(11), int(22), int(33)]);
    // A TreeSet of 11, 22, 33.
    let set = || JavaValue::Set(vec![int(11), int(22), int(33)]);
    Bean::new(&class, object_to_string(&class))
        .getter("getList", JClass::List, move || Ok(list()))
        .getter("getLinkedList", JClass::List, move || Ok(list()))
        .getter("getSet", JClass::Set, move || Ok(set()))
        .getter("getIterator", JClass::Iterator, || Ok(JavaValue::Iterator(vec![int(11), int(22), int(33)])))
        .getter("getEmptyList", JClass::List, || Ok(JavaValue::List(Vec::new())))
        .getter("getEmptyLinkedList", JClass::List, || Ok(JavaValue::List(Vec::new())))
        .getter("getEmptySet", JClass::Set, || Ok(JavaValue::Set(Vec::new())))
        .getter("getEmptyIterator", JClass::Iterator, || Ok(JavaValue::Iterator(Vec::new())))
        .getter("getHashEx2s", JClass::List, || Ok(JavaValue::List(maps_wrapped_as_ex2(hash_ex2_entries()))))
        .getter("getEmptyHashes", JClass::List, || {
            let mut maps = maps_wrapped_as_ex2(Vec::new());
            maps.push(JavaValue::Model(Rc::new(JavaMapHash::with_class(
                Vec::new(),
                false,
                "freemarker.template.DefaultMapAdapter",
            ))));
            Ok(JavaValue::List(maps))
        })
        .getter("getHashNonEx2", JClass::Host("freemarker.template.TemplateHashModelEx".into()), || {
            Ok(JavaValue::Model(Rc::new(NonEx2MapAdapter(vec![("k1", 11), ("k2", 22)]))))
        })
        .model()
}

/// `MultiModel1`: a hash, a sequence and a string at once.
pub struct MultiModel1 {
    sub_model: Model,
    list_hash_model1: Model,
    list_hash_model2: Model,
    list_model: Model,
    hash_model: Model,
}

impl MultiModel1 {
    pub fn new() -> MultiModel1 {
        let mut items: Vec<Option<Model>> =
            (0..10).map(|i| Some(SimpleScalar::model(format!("Model1 value: {i}")))).collect();
        items.push(Some(Rc::new(MultiModel3)));
        let hash = SimpleHash::new();
        hash.put("nested", Rc::new(MultiModel3));
        MultiModel1 {
            sub_model: Rc::new(MultiModel2),
            list_hash_model1: Rc::new(MultiModel4),
            list_hash_model2: Rc::new(MultiModel5(SimpleScalar::model("Dummy to make list non-empty"))),
            list_model: SimpleSequence::model(items),
            hash_model: Rc::new(hash),
        }
    }
}

impl TemplateModel for MultiModel1 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.MultiModel1"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl HashModel for MultiModel1 {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(match key {
            "model2" => Some(self.sub_model.clone()),
            "modellist" => Some(self.list_model.clone()),
            "selftest" => Some(SimpleScalar::model("Selftest of a hash from MultiModel1")),
            "one" => Some(self.list_hash_model1.clone()),
            "two" => Some(self.list_hash_model2.clone()),
            "size" => Some(SimpleScalar::model("Nasty!")),
            "nesting1" => Some(self.hash_model.clone()),
            _ => None,
        })
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}
impl SequenceModel for MultiModel1 {
    fn size(&self) -> ModelResult<usize> {
        self.list_model.as_sequence().unwrap().size()
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        self.list_model.as_sequence().unwrap().get(index)
    }
}
impl ScalarModel for MultiModel1 {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("MultiModel1 as a string!".into()))
    }
}

/// `MultiModel2`: a string and a `TemplateMethodModel` (arguments as strings).
struct MultiModel2;
impl TemplateModel for MultiModel2 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.MultiModel2"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl ScalarModel for MultiModel2 {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("Model2 is alive!".into()))
    }
}
impl MethodModel for MultiModel2 {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let mut s = String::from("Arguments are:<br />");
        for a in &args {
            s.push_str(&a.as_ref().unwrap().as_scalar().unwrap().get_as_string()?.unwrap_or_default());
            s.push_str("<br />");
        }
        Ok(Some(SimpleScalar::model(s)))
    }
    fn wants_strings(&self) -> bool {
        true
    }
}

/// `MultiModel3`: a string and a hash.
struct MultiModel3;
impl TemplateModel for MultiModel3 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.MultiModel3"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl ScalarModel for MultiModel3 {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("Model3 is alive!".into()))
    }
}
impl HashModel for MultiModel3 {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(match key {
            "selftest" => Some(SimpleScalar::model("Selftest from MultiModel3!")),
            "message" => Some(SimpleScalar::model("Hello world from MultiModel3!")),
            _ => None,
        })
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

/// `MultiModel4`: an empty sequence (a `LegacyList`) and a hash.
struct MultiModel4;
impl TemplateModel for MultiModel4 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.MultiModel4"
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl SequenceModel for MultiModel4 {
    fn size(&self) -> ModelResult<usize> {
        Ok(0)
    }
    fn get(&self, _: usize) -> ModelResult<Option<Model>> {
        // SimpleSequence.get past the end
        Ok(None)
    }
}
impl HashModel for MultiModel4 {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok((key == "size").then(|| SimpleScalar::model("Key size, not the listSize method.")))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(true)
    }
}

/// `MultiModel5`: a one-item sequence (a `LegacyList`) and a hash.
struct MultiModel5(Model);
impl TemplateModel for MultiModel5 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.MultiModel5"
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}
impl SequenceModel for MultiModel5 {
    fn size(&self) -> ModelResult<usize> {
        Ok(1)
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        Ok((index == 0).then(|| self.0.clone()))
    }
}
impl HashModel for MultiModel5 {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok((key == "empty").then(|| SimpleScalar::model("Dummy hash value, for test purposes.")))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

/// `TemplateTestCase.TestMethod`: a `TemplateMethodModel` returning "x".
pub struct TestMethod;
impl TemplateModel for TestMethod {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.TemplateTestCase$TestMethod"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl MethodModel for TestMethod {
    fn exec(&self, _: Args) -> ModelResult<Option<Model>> {
        Ok(Some(SimpleScalar::model("x")))
    }
    fn wants_strings(&self) -> bool {
        true
    }
}

/// `TemplateTestCase.TestNode`: an element node named "name", without parent, children or namespace.
pub struct TestNode;
impl TemplateModel for TestNode {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.TemplateTestCase$TestNode"
    }
    fn as_node(&self) -> Option<&dyn NodeModel> {
        Some(self)
    }
}
impl NodeModel for TestNode {
    fn node_name(&self) -> ModelResult<String> {
        Ok("name".into())
    }
    fn node_type(&self) -> ModelResult<String> {
        Ok("element".into())
    }
    fn node_namespace(&self) -> ModelResult<Option<String>> {
        Ok(None)
    }
    fn parent_node(&self) -> ModelResult<Option<Model>> {
        Ok(None)
    }
    fn child_nodes(&self) -> ModelResult<Option<Model>> {
        Ok(None)
    }
}

/// `TemplateTestCase.TestBean`: `m(int)`, and `mOverloaded(int)` / `mOverloaded(String)`.
pub fn test_bean() -> Model {
    use JClass::*;
    let class = "freemarker.test.templatesuite.TemplateTestCase$TestBean";
    Bean::new(class, object_to_string(class))
        .method("m", &[PrimInt], false, PrimInt, |a| Ok(int(int_arg(&a[0]).wrapping_mul(10))))
        .method("mOverloaded", &[PrimInt], false, PrimInt, |a| Ok(int(int_arg(&a[0]).wrapping_mul(10))))
        .method("mOverloaded", &[String], false, String, |a| Ok(string(java_to_string(&a[0])?.to_uppercase())))
        .model()
}

/// `DefaultNonListCollectionAdapter.adapt(new HashSet<>(), null)`: an empty `TemplateCollectionModelEx`.
pub struct EmptyCollectionEx;
impl TemplateModel for EmptyCollectionEx {
    fn class_name(&self) -> &str {
        "freemarker.template.DefaultNonListCollectionAdapter"
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}
impl CollectionModel for EmptyCollectionEx {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(Vec::new())
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(0))
    }
}

/// A `java.util.HashMap` as `DefaultObjectWrapper` 2.3.0 wraps it (a `SimpleHash` copy).
pub fn hash_map(entries: Vec<(JavaValue, JavaValue)>) -> Model {
    beans::wrap(JavaValue::Map { entries, sorted: false }).unwrap().unwrap()
}

pub fn java_string(s: &str) -> JavaValue {
    string(s)
}

/// `BooleanVsStringMethods`: `expectsString(String)`, `expectsBoolean(boolean)`, and `overloaded` with a `String` and
/// a `boolean` variation.
pub fn boolean_vs_string_methods() -> Model {
    use JClass::*;
    let class = format!("{MODELS}BooleanVsStringMethods");
    Bean::new(&class, object_to_string(&class))
        .method("expectsString", &[String], false, String, |a| Ok(a[0].clone()))
        .method("expectsBoolean", &[PrimBoolean], false, PrimBoolean, |a| Ok(a[0].clone()))
        .method("overloaded", &[String], false, String, |a| Ok(string(format!("String {}", java_to_string(&a[0])?))))
        .method("overloaded", &[PrimBoolean], false, String, |a| {
            Ok(string(format!("boolean {}", java_to_string(&a[0])?)))
        })
        .model()
}

/// `BooleanAndStringTemplateModel`: a boolean (`true`) that is also a string (`"theStringValue"`).
pub struct BooleanAndString;
impl TemplateModel for BooleanAndString {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.BooleanAndStringTemplateModel"
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl BooleanModel for BooleanAndString {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(true)
    }
}
impl ScalarModel for BooleanAndString {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("theStringValue".into()))
    }
}

/// `new BooleanModel(Boolean.TRUE, beansWrapper)`: a `BeanModel` (an extended hash of `java.lang.Boolean`'s public
/// members, not a string) that is a `TemplateBooleanModel`. Only the members the suite's templates could reach are
/// described (`booleanValue()`, `toString()`); no template of the suite reads any.
pub struct BeansBoolean {
    value: bool,
    bean: BeanModel,
}
impl BeansBoolean {
    pub fn model(value: bool) -> Model {
        let s = if value { "true" } else { "false" };
        let bean = Bean::new("java.lang.Boolean", s)
            .method("booleanValue", &[], false, JClass::PrimBoolean, move |_| Ok(JavaValue::Boolean(value)))
            .method("toString", &[], false, JClass::String, move |_| Ok(string(s)));
        Rc::new(BeansBoolean { value, bean: BeanModel::new(Rc::new(bean)) })
    }
}
impl TemplateModel for BeansBoolean {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.BooleanModel"
    }
    fn wrapped_class_name(&self) -> Option<&str> {
        Some("java.lang.Boolean")
    }
    fn as_boolean(&self) -> Option<&dyn BooleanModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        self.bean.as_hash()
    }
    fn bean_is_empty(&self) -> Option<ModelResult<bool>> {
        Some(Ok(false))
    }
    fn bean_classic_string(&self) -> Option<String> {
        Some(self.value.to_string())
    }
}
impl BooleanModel for BeansBoolean {
    fn get_as_boolean(&self) -> ModelResult<bool> {
        Ok(self.value)
    }
}

/// `SimpleTestMethod`: a plain `TemplateMethodModel` (its arguments as strings) describing its argument list.
pub struct SimpleTestMethod;
impl TemplateModel for SimpleTestMethod {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.SimpleTestMethod"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl MethodModel for SimpleTestMethod {
    fn wants_strings(&self) -> bool {
        true
    }
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        Ok(Some(SimpleScalar::model(match args.len() {
            0 => "Empty list provided".to_string(),
            1 => {
                let a = args[0].as_ref().and_then(|m| m.as_scalar().map(|s| s.get_as_string()));
                let a = match a {
                    Some(r) => r?.unwrap_or_else(|| "null".into()),
                    None => "null".into(),
                };
                format!("Single argument value is: {a}")
            }
            n => format!("Argument size is: {n}"),
        })))
    }
}

/// A `String[]` as `BeansWrapper` wraps it: an `ArrayModel`, a `BeanModel` that is a sequence (and collection) of the
/// elements. Its `toString()` is the array's, `[Ljava.lang.String;@` and an identity hash code (fixed here; the
/// suite compares only the part before the `;`).
pub struct BeansArray(pub Vec<&'static str>);
impl TemplateModel for BeansArray {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.ArrayModel"
    }
    fn wrapped_class_name(&self) -> Option<&str> {
        Some("[Ljava.lang.String;")
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
    fn bean_is_empty(&self) -> Option<ModelResult<bool>> {
        Some(Ok(self.0.is_empty()))
    }
    fn bean_classic_string(&self) -> Option<String> {
        Some("[Ljava.lang.String;@5ca881b5".into())
    }
}
impl SequenceModel for BeansArray {
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        Ok(self.0.get(index).map(|s| SimpleScalar::model(*s)))
    }
    fn size(&self) -> ModelResult<usize> {
        Ok(self.0.len())
    }
}
impl CollectionModel for BeansArray {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(self.0.iter().map(|s| Some(SimpleScalar::model(*s))).collect())
    }
}
