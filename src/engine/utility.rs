//! The `TemplateModel`s FreeMarker ships in `freemarker.template.utility` that a template can instantiate with `?new`
//! (`StandardCompress`, `HtmlEscape`, `XmlEscape`, `NormalizeNewlines`, `CaptureOutput`), and `?new`'s class lookup:
//! [`standard_classes`] is the part of the class path this port provides. `Execute`, `ObjectConstructor` and
//! `JythonRuntime` run JVM code and are not provided; neither is any other Java class, so `?new` of one fails as
//! `Class.forName` of a missing class does.

use std::rc::Rc;

use indexmap::IndexMap;

use crate::engine::{DirectiveCall, Flow, TransformModel, namespace_of, standard_compress_mode};
use crate::model::*;

/// A public constructor as `BeansWrapper.newInstance(class, arguments)` calls it: the arguments as models, the new
/// instance, or the `TemplateModelException` of a call that matches no constructor.
pub type Constructor = Rc<dyn Fn(Args) -> ModelResult<Model>>;

/// The classes of `freemarker.template.utility` a template can instantiate, by fully qualified name.
pub fn standard_classes() -> IndexMap<String, Constructor> {
    let mut m: IndexMap<String, Constructor> = IndexMap::new();
    let no_arg = |class: &'static str, make: fn() -> Model| -> Constructor {
        Rc::new(move |args: Args| {
            check_no_args(class, &args)?;
            Ok(make())
        })
    };
    m.insert(HTML_ESCAPE.into(), no_arg(HTML_ESCAPE, || Rc::new(HtmlEscape)));
    m.insert(XML_ESCAPE.into(), no_arg(XML_ESCAPE, || Rc::new(XmlEscape)));
    m.insert(NORMALIZE_NEWLINES.into(), no_arg(NORMALIZE_NEWLINES, || Rc::new(NormalizeNewlines)));
    m.insert(CAPTURE_OUTPUT.into(), no_arg(CAPTURE_OUTPUT, || Rc::new(CaptureOutput)));
    m.insert(
        STANDARD_COMPRESS.into(),
        Rc::new(|args: Args| match args.as_slice() {
            [] => Ok(Rc::new(StandardCompress) as Model),
            // StandardCompress(int defaultBufferSize): the buffer size changes nothing in the output. BeansWrapper
            // below 2.3.21 converts any number to int.
            [Some(n)] if n.as_number().is_some() => Ok(Rc::new(StandardCompress) as Model),
            _ => Err(no_compatible_overload(
                STANDARD_COMPRESS,
                &args,
                &[
                    &format!("{STANDARD_COMPRESS}.{STANDARD_COMPRESS}()"),
                    &format!("{STANDARD_COMPRESS}.{STANDARD_COMPRESS}(int)"),
                ],
            )),
        }),
    );
    m
}

/// `BeanModel` and its subclasses (`freemarker.ext.beans`), which `?new` refuses to instantiate.
pub const BEAN_MODEL_CLASSES: &[&str] = &[
    "freemarker.ext.beans.BeanModel",
    "freemarker.ext.beans.APIModel",
    "freemarker.ext.beans.ArrayModel",
    "freemarker.ext.beans.BooleanModel",
    "freemarker.ext.beans.CollectionModel",
    "freemarker.ext.beans.DateModel",
    "freemarker.ext.beans.EnumerationModel",
    "freemarker.ext.beans.IteratorModel",
    "freemarker.ext.beans.MapModel",
    "freemarker.ext.beans.NumberModel",
    "freemarker.ext.beans.ResourceBundleModel",
    "freemarker.ext.beans.StringModel",
];

pub const HTML_ESCAPE: &str = "freemarker.template.utility.HtmlEscape";
pub const XML_ESCAPE: &str = "freemarker.template.utility.XmlEscape";
pub const NORMALIZE_NEWLINES: &str = "freemarker.template.utility.NormalizeNewlines";
pub const STANDARD_COMPRESS: &str = "freemarker.template.utility.StandardCompress";
pub const CAPTURE_OUTPUT: &str = "freemarker.template.utility.CaptureOutput";

/// `SimpleMethod.unwrapArguments` of a class's only constructor, which takes no arguments.
pub fn check_no_args(class: &str, args: &Args) -> ModelResult<()> {
    if args.is_empty() {
        return Ok(());
    }
    Err(ModelError::core(format!(
        "Java constructor \"{class}.{class}()\" takes 0 arguments, but {} was given.",
        args.len()
    )))
}

/// `EmptyMemberAndArguments`'s error for overloaded constructors at BeansWrapper 2.3.0: none takes the argument
/// count, or (with one taking it) an argument doesn't unwrap to its parameter type.
fn no_compatible_overload(_class: &str, args: &Args, members: &[&str]) -> ModelError {
    let reason = if args.len() == 1 {
        "can't convert (unwrap) the 1st argument to the desired Java type."
    } else {
        "wrong number of arguments."
    };
    let types: Vec<String> = args.iter().map(|a| ftl_type_description(a.as_deref())).collect();
    ModelError::core(format!(
        "No compatible overloaded variation was found; {reason}\nThe FTL type of the argument values were: {}.\n\
         The matching overload was searched among these members:\n    {}\n\n----\nTip: You seem to use BeansWrapper \
         with incompatibleImprovements set below 2.3.21. If you think this error is unfounded, enabling 2.3.21 fixes \
         may helps. See version history for more.\n----",
        types.join(", "),
        members.join(",\n    ")
    ))
}

macro_rules! transform_model {
    ($t:ty, $class:expr) => {
        impl TemplateModel for $t {
            fn class_name(&self) -> &str {
                $class
            }
            fn as_transform(&self) -> Option<&dyn TransformModel> {
                Some(self)
            }
        }
    };
}

/// Renders the body and writes `f` of what it wrote (a writer that filters, then passes on).
pub fn filter_body(call: &mut DirectiveCall<'_, '_>, f: impl FnOnce(&str) -> String) -> Result<(), Flow> {
    let body = if call.has_body() { call.render_body_to_string()? } else { String::new() };
    let out = f(&body);
    call.write(&out);
    Ok(())
}

/// `HtmlEscape`: `<`, `>`, `&` and `"` as entities (not `'`).
pub struct HtmlEscape;
transform_model!(HtmlEscape, HTML_ESCAPE);
impl TransformModel for HtmlEscape {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        filter_body(call, |s| escape_chars(s, false))
    }
}

/// `XmlEscape`: `<`, `>`, `&`, `"` and `'` as entities.
pub struct XmlEscape;
transform_model!(XmlEscape, XML_ESCAPE);
impl TransformModel for XmlEscape {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        filter_body(call, |s| escape_chars(s, true))
    }
}

fn escape_chars(s: &str, apos: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' if apos => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// `NormalizeNewlines`: the body's lines (`BufferedReader.readLine`: split at CR, LF or CRLF) each followed by the
/// JVM's line separator (LF on Keycloak's Linux image), the first line dropped when it is empty.
pub struct NormalizeNewlines;
transform_model!(NormalizeNewlines, NORMALIZE_NEWLINES);
impl TransformModel for NormalizeNewlines {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        filter_body(call, normalize_newlines)
    }
}

pub fn normalize_newlines(s: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        match rest.find(['\r', '\n']) {
            None => {
                lines.push(rest);
                rest = "";
            }
            Some(i) => {
                lines.push(&rest[..i]);
                let skip = if rest[i..].starts_with("\r\n") { 2 } else { 1 };
                rest = &rest[i + skip..];
            }
        }
    }
    let mut out = String::with_capacity(s.len() + 1);
    for (i, l) in lines.iter().enumerate() {
        if i == 0 && l.is_empty() {
            continue;
        }
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// `StandardCompress`: the `#compress` filter, with the `single_line` (boolean) and `buffer_size` (number)
/// arguments.
pub struct StandardCompress;
transform_model!(StandardCompress, STANDARD_COMPRESS);
impl TransformModel for StandardCompress {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        if let Some(Some(v)) = call.params.iter().find(|(n, _)| n == "buffer_size").map(|(_, v)| v) {
            if v.as_number().is_none() {
                return Err(call.model_error("Expecting numerical argument to buffer_size"));
            }
        }
        let mut single_line = false;
        if let Some(Some(v)) = call.params.iter().find(|(n, _)| n == "single_line").map(|(_, v)| v.clone()) {
            match v.as_boolean() {
                Some(b) => single_line = b.get_as_boolean().map_err(|e| call.env.model_error(e))?,
                None => return Err(call.model_error("Expecting boolean argument to single_line")),
            }
        }
        filter_body(call, |s| standard_compress_mode(s, single_line))
    }
}

/// `CaptureOutput` (deprecated, superseded by `<#assign x>...</#assign>`): the body's output, stored in the variable
/// the `var`, `local` or `global` argument names (`var` optionally in the `namespace` argument).
pub struct CaptureOutput;
transform_model!(CaptureOutput, CAPTURE_OUTPUT);
impl TransformModel for CaptureOutput {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        const ERRMSG: &str = "Must specify the name of the variable in which to capture the output with the 'var' or \
                              'local' or 'global' parameter.";
        // `args.get(...)`: a null-valued argument counts as absent, yet as an entry of the map for `size()`.
        let get = |n: &str| call.params.iter().find(|(k, _)| k == n).and_then(|(_, v)| v.clone());
        let ns_model = get("namespace");
        let (mut local, mut global) = (false, false);
        let var_model = match get("var") {
            Some(v) => v,
            None => match get("local") {
                Some(v) => {
                    local = true;
                    v
                }
                None => match get("global") {
                    Some(v) => {
                        global = true;
                        v
                    }
                    None => return Err(call.model_error(ERRMSG)),
                },
            },
        };
        let mut ns = None;
        if call.params.len() == 2 {
            let Some(nsm) = &ns_model else { return Err(call.model_error("Second parameter can only be namespace")) };
            if local {
                return Err(call.model_error("Cannot specify namespace for a local assignment"));
            }
            if global {
                return Err(call.model_error("Cannot specify namespace for a global assignment"));
            }
            match namespace_of(nsm) {
                Some(n) => ns = Some(n),
                None => {
                    let msg = format!("namespace parameter does not specify a namespace. It is a {}", nsm.class_name());
                    return Err(call.model_error(&msg));
                }
            }
        } else if call.params.len() != 1 {
            return Err(call.model_error("Bad parameters. Use only one of 'var' or 'local' or 'global' parameters."));
        }
        let Some(scalar) = var_model.as_scalar() else {
            return Err(call.model_error("'var' or 'local' or 'global' parameter doesn't evaluate to a string"));
        };
        let Some(var_name) = scalar.get_as_string().map_err(|e| call.env.model_error(e))? else {
            return Err(call.model_error("'var' or 'local' or 'global' parameter evaluates to null string"));
        };
        let body = if call.has_body() { call.render_body_to_string()? } else { String::new() };
        let result = SimpleScalar::model(body);
        if local {
            if !call.env.set_local_variable(&var_name, result) {
                // Thrown from Writer.close() as an IOException, which leaves Template.process as it is.
                return Err(Flow::Error(Box::new(crate::engine::error::TemplateError {
                    class: "java.io.IOException".into(),
                    message: format!("Could not set variable {var_name}: Not executing macro body"),
                    description: format!("Could not set variable {var_name}: Not executing macro body"),
                    position: None,
                })));
            }
        } else if global {
            call.env.set_global_variable(&var_name, result);
        } else if let Some(ns) = ns {
            ns.put(&var_name, result);
        } else {
            call.env.set_variable(&var_name, result);
        }
        Ok(())
    }
}
