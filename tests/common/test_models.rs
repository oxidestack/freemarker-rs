//! Ports of upstream's template-suite test models that templates instantiate with `?new`
//! (`freemarker.test.templatesuite.models`): `TransformHashWrapper` with `TransformMethodWrapper1`/`2` and
//! `TransformModel1`, and `NewTestModel`; and reference/OverloadedMethods2Model.java. reference/reference.sh compiles
//! the originals for the render cases.

use std::rc::Rc;

use freemarker::engine::utility::{HtmlEscape, StandardCompress, XmlEscape, filter_body};
use freemarker::engine::{Configuration, DirectiveCall, Flow, TransformModel};
use freemarker::model::*;

const MODELS: &str = "freemarker.test.templatesuite.models.";

/// Makes the test models instantiable with `?new`, as they are on upstream's test class path.
pub fn register(cfg: &mut Configuration) {
    cfg.classes.insert(
        format!("{MODELS}TransformHashWrapper"),
        Rc::new(|args: Args| {
            freemarker::engine::utility::check_no_args(
                "freemarker.test.templatesuite.models.TransformHashWrapper",
                &args,
            )?;
            Ok(Rc::new(TransformHashWrapper::new()) as Model)
        }),
    );
    cfg.classes.insert(format!("{MODELS}NewTestModel"), Rc::new(new_test_model));
    cfg.classes.insert(
        "OverloadedMethods2Model".into(),
        Rc::new(|args: Args| {
            freemarker::engine::utility::check_no_args("OverloadedMethods2Model", &args)?;
            Ok(Rc::new(OverloadedMethods2Model) as Model)
        }),
    );
}

/// reference/OverloadedMethods2Model.java: a method returning `OverloadedMethods2` with its methods in the order its
/// argument names (`"inc"` or `"desc"`, the case's `DefaultObjectWrapperInc2003020` / `Desc2003020`).
struct OverloadedMethods2Model;
impl TemplateModel for OverloadedMethods2Model {
    fn class_name(&self) -> &str {
        "OverloadedMethods2Model"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl MethodModel for OverloadedMethods2Model {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let order = args[0].as_ref().and_then(|m| m.as_scalar()).map(|s| s.get_as_string()).transpose()?.flatten();
        Ok(Some(super::overloaded_methods_2::overloaded_methods_2(order.as_deref() == Some("desc"))))
    }
}

/// `NewTestModel`: a string set by its constructor (`()`, `(String)`, `(long)`, `(Object, Serializable)`).
struct NewTestModel(String);
impl TemplateModel for NewTestModel {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.NewTestModel"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl ScalarModel for NewTestModel {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(self.0.clone()))
    }
}

fn unwrap_to_string(m: &Option<Model>) -> String {
    match m {
        None => "null".into(),
        Some(m) => {
            if let Some(n) = m.as_number() {
                n.get_as_number().unwrap().to_java_string()
            } else if let Some(s) = m.as_scalar() {
                s.get_as_string().unwrap().unwrap_or_default()
            } else if let Some(b) = m.as_boolean() {
                b.get_as_boolean().unwrap().to_string()
            } else {
                m.class_name().to_string()
            }
        }
    }
}

fn new_test_model(args: Args) -> ModelResult<Model> {
    let s = match args.as_slice() {
        [] => "default constructor".to_string(),
        [Some(n)] if n.as_number().is_some() => n.as_number().unwrap().get_as_number()?.to_i64().to_string(),
        [a] => unwrap_to_string(a),
        [a, b] => format!("{}:{}", unwrap_to_string(a), unwrap_to_string(b)),
        _ => return Err(ModelError::core("No compatible overloaded variation was found; wrong number of arguments.")),
    };
    Ok(Rc::new(NewTestModel(s)))
}

/// `TransformHashWrapper`: a hash of transforms (and methods returning transforms) that is also a string.
struct TransformHashWrapper(SimpleHash);
impl TransformHashWrapper {
    fn new() -> TransformHashWrapper {
        let h = SimpleHash::new();
        h.put("htmlEscape", Rc::new(HtmlEscape));
        h.put("compress", Rc::new(StandardCompress));
        h.put("escape", Rc::new(TransformMethodWrapper1));
        h.put("special", Rc::new(TransformMethodWrapper2));
        TransformHashWrapper(h)
    }
}
impl TemplateModel for TransformHashWrapper {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.TransformHashWrapper"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
}
impl HashModel for TransformHashWrapper {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(self.0.map.borrow().get(key).cloned().flatten())
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}
impl ScalarModel for TransformHashWrapper {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some("Utility transformations".into()))
    }
}

/// `TransformMethodWrapper1`: `XmlEscape` for the argument "xml", else `HtmlEscape`.
struct TransformMethodWrapper1;
impl TemplateModel for TransformMethodWrapper1 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.TransformMethodWrapper1"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl MethodModel for TransformMethodWrapper1 {
    fn wants_strings(&self) -> bool {
        true
    }
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let xml = args.first().map(unwrap_to_string).as_deref() == Some("xml");
        Ok(Some(if xml { Rc::new(XmlEscape) } else { Rc::new(HtmlEscape) }))
    }
}

/// `TransformMethodWrapper2`: a `TransformModel1` set up by the arguments ("quote", "tag", "ampersand", else the
/// comment).
struct TransformMethodWrapper2;
impl TemplateModel for TransformMethodWrapper2 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.TransformMethodWrapper2"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}
impl MethodModel for TransformMethodWrapper2 {
    fn wants_strings(&self) -> bool {
        true
    }
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let mut t = TransformModel1 { ampersands: false, quotes: false, tags: false, comment: String::new() };
        for a in &args {
            match unwrap_to_string(a).as_str() {
                "quote" => t.quotes = true,
                "tag" => t.tags = true,
                "ampersand" => t.ampersands = true,
                other => t.comment = other.to_string(),
            }
        }
        Ok(Some(Rc::new(t)))
    }
}

/// `TransformModel1`: escapes `&`, `<` `>`, and quotes as configured, and replaces the first `*` with the comment.
struct TransformModel1 {
    ampersands: bool,
    quotes: bool,
    tags: bool,
    comment: String,
}
impl TemplateModel for TransformModel1 {
    fn class_name(&self) -> &str {
        "freemarker.test.templatesuite.models.TransformModel1"
    }
    fn as_transform(&self) -> Option<&dyn TransformModel> {
        Some(self)
    }
}
impl TransformModel for TransformModel1 {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        filter_body(call, |s| {
            let mut out = String::new();
            let mut comment_sent = false;
            for c in s.chars() {
                match c {
                    '&' if self.ampersands => out.push_str("&amp;"),
                    '<' if self.tags => out.push_str("&lt;"),
                    '>' if self.tags => out.push_str("&gt;"),
                    '"' if self.quotes => out.push_str("&quot;"),
                    '\'' if self.quotes => out.push_str("&apos;"),
                    '*' if !comment_sent => {
                        out.push_str(&self.comment);
                        comment_sent = true;
                    }
                    c => out.push(c),
                }
            }
            out
        })
    }
}
