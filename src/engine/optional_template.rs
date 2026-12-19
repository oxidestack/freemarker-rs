//! `.get_optional_template` (`GetOptionalTemplateMethod`): a template loaded if it exists, with `exists`, and (when
//! it does) an `include` directive and an `import` method.

use std::rc::Rc;

use crate::engine::builtins::{arg_count, method_arg_type_error};
use crate::engine::{DirectiveCall, DirectiveModel, Environment, Flow, R, TRef};
use crate::lexer::jquote;
use crate::model::*;

/// A method that needs the environment it is called in (FreeMarker's `Environment.getCurrentEnvironment()`), which
/// [`MethodModel::exec`] doesn't get: the engine calls [`EnvMethod::call`] instead.
pub(crate) struct EnvMethod {
    class: &'static str,
    #[allow(clippy::type_complexity)]
    f: Box<dyn Fn(&mut Environment, Args) -> R<Option<Model>>>,
}

impl EnvMethod {
    pub(crate) fn call(&self, env: &mut Environment, args: Args) -> R<Option<Model>> {
        (self.f)(env, args)
    }
}

impl TemplateModel for EnvMethod {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl MethodModel for EnvMethod {
    /// Reached only when something other than a method call invokes it (the engine's calls go to `call`).
    fn exec(&self, _args: Args) -> ModelResult<Option<Model>> {
        Err(ModelError::unchecked(
            "java.lang.IllegalStateException",
            "No freemarer.core.Environment is associated to the current thread.",
        ))
    }
}

/// `.get_optional_template` or `.getOptionalTemplate` (`builtin_var_name`), as `BuiltinVariable` returns it.
pub(crate) fn get_optional_template_method(builtin_var_name: &str) -> Model {
    let method_name = format!(".{builtin_var_name}");
    Rc::new(EnvMethod {
        class: "freemarker.core.GetOptionalTemplateMethod",
        f: Box::new(move |env, args| exec(env, &method_name, args)),
    })
}

/// `GetOptionalTemplateMethod.exec`.
fn exec(env: &mut Environment, method_name: &str, args: Args) -> R<Option<Model>> {
    let me = |env: &Environment, e: ModelError| env.model_error(e);
    arg_count(method_name, &args, 1, 2).map_err(|e| me(env, e))?;

    let abs_template_name = {
        let arg = args[0].as_ref();
        let Some(s) = arg.and_then(|m| m.as_scalar()) else {
            return Err(me(env, method_arg_type_error(method_name, 0, "string", arg)));
        };
        let template_name = s.get_as_string().map_err(|e| me(env, e))?.unwrap_or_default();
        let current = env.current_template();
        env.to_full_template_name(&current.name, &template_name)
    };

    let invalid =
        |details: String| ModelError::core(format!("{method_name}(...) argument #2 had invalid value: {details}"));
    let mut encoding: Option<String> = None;
    let mut parse = true;
    if args.len() > 1 {
        let arg = args[1].as_ref();
        let Some(options) = arg.and_then(|m| m.as_hash()).filter(|h| h.keys().is_some()) else {
            return Err(me(env, method_arg_type_error(method_name, 1, "extended hash", arg)));
        };
        let pairs = match options.key_value_pairs() {
            Some(p) => p.map_err(|e| me(env, e))?,
            None => {
                let keys = options.keys().unwrap().map_err(|e| me(env, e))?;
                let mut pairs = Vec::new();
                for k in keys {
                    let v = match k.as_scalar() {
                        Some(s) => {
                            let ks = s.get_as_string().map_err(|e| me(env, e))?.unwrap_or_default();
                            options.get(&ks).map_err(|e| me(env, e))?
                        }
                        None => None,
                    };
                    pairs.push((Some(k), v));
                }
                pairs
            }
        };
        for (k, value) in pairs {
            let opt_name = match k.as_ref().and_then(|k| k.as_scalar()) {
                Some(s) => s.get_as_string().map_err(|e| me(env, e))?.unwrap_or_default(),
                None => {
                    return Err(me(
                        env,
                        invalid(format!(
                            "All keys in the options hash must be strings, but found {}",
                            a_or_an_type(k.as_ref())
                        )),
                    ));
                }
            };
            match opt_name.as_str() {
                "encoding" => match value.as_ref().and_then(|v| v.as_scalar()) {
                    Some(s) => encoding = Some(s.get_as_string().map_err(|e| me(env, e))?.unwrap_or_default()),
                    None => {
                        return Err(me(
                            env,
                            invalid(format!(
                                "The value of the {} option must be a string, but it was {}.",
                                jquote("encoding"),
                                a_or_an_type(value.as_ref())
                            )),
                        ));
                    }
                },
                "parse" => match value.as_ref().and_then(|v| v.as_boolean()) {
                    Some(b) => parse = b.get_as_boolean().map_err(|e| me(env, e))?,
                    None => {
                        return Err(me(
                            env,
                            invalid(format!(
                                "The value of the {} option must be a boolean, but it was {}.",
                                jquote("parse"),
                                a_or_an_type(value.as_ref())
                            )),
                        ));
                    }
                },
                _ => {
                    return Err(me(
                        env,
                        invalid(format!(
                            "Unsupported option {}; valid names are: {}, {}.",
                            jquote(&opt_name),
                            jquote("encoding"),
                            jquote("parse")
                        )),
                    ));
                }
            }
        }
    }

    // `env.getTemplateForInclusion(absTemplateName, encoding, parse, ignoreMissing = true)`.
    let template = match env.get_template(&abs_template_name, encoding.as_deref(), parse) {
        Ok(t) => Some(t),
        Err(e) if e.class == super::NOT_FOUND => None,
        Err(_) => {
            return Err(me(
                env,
                ModelError::core(format!(
                    "I/O error when trying to load optional template {}; see cause exception",
                    jquote(&abs_template_name)
                )),
            ));
        }
    };

    let result = SimpleHash::new();
    result.put("exists", BooleanValue::model(template.is_some()));
    // If the template is missing, result.include and such will be missing too, so that a default can be
    // conveniently provided like in <@optTemp.include!myDefaultMacro />.
    if let Some(template) = template {
        result.put("include", Rc::new(IncludeDirective(template.clone())));
        result.put(
            "import",
            Rc::new(EnvMethod {
                class: "freemarker.core.GetOptionalTemplateMethod$2",
                f: Box::new(move |env, args| {
                    if !args.is_empty() {
                        return Err(env.model_error(ModelError::new("This method supports no parameters.")));
                    }
                    let ns = env.import_loaded_lib(template.clone(), None)?;
                    Ok(Some(ns as Model))
                }),
            }),
        );
    }
    Ok(Some(Rc::new(result)))
}

/// `a` / `an` and `_DelayedFTLTypeDescription`.
fn a_or_an_type(m: Option<&Model>) -> String {
    super::a_or_an(&ftl_type_description(m.map(|m| m.as_ref())))
}

/// The `include` directive of an existing optional template: `env.include(template)`.
struct IncludeDirective(TRef);

impl TemplateModel for IncludeDirective {
    fn class_name(&self) -> &str {
        "freemarker.core.GetOptionalTemplateMethod$1"
    }
    fn as_directive(&self) -> Option<&dyn DirectiveModel> {
        Some(self)
    }
}

impl DirectiveModel for IncludeDirective {
    fn execute(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        const TE: &str = "freemarker.template.TemplateException";
        if !call.params.is_empty() {
            return Err(call.error_with_class(TE, "This directive supports no parameters."));
        }
        if !call.loop_vars.is_empty() {
            return Err(call.error_with_class(TE, "This directive supports no loop variables."));
        }
        if call.has_body() {
            return Err(call.error_with_class(TE, "This directive supports no nested content."));
        }
        call.env.include_template(&self.0)
    }
}
