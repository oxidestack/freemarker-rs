//! Dynamic templates and objects: `?new` (`NewBI`), `?interpret` (`Interpret`), `?eval` and `?eval_json`
//! (`BuiltInsForStringsMisc`, `JSONParser`).

use std::rc::Rc;

use indexmap::IndexMap;

use crate::ast::{BuiltIn, BuiltInBinding, Expr, ExprKind};
use crate::engine::error::Desc;
use crate::engine::utility::{BEAN_MODEL_CLASSES, Constructor};
use crate::engine::{DirectiveCall, Environment, Flow, LoadedTemplate, R, TRef, TransformModel};
use crate::lexer::jquote;
use crate::model::*;
use crate::number::{BigDecimal, Number};

/// `_MessageUtil.EMBEDDED_MESSAGE_BEGIN` / `_END`.
const BEGIN: &str = "\n---begin-message---\n";
const END: &str = "\n---end-message---";

/// `?new`: the class named by the target (`evalAndCoerceToPlainText`), resolved as the unrestricted
/// `TemplateClassResolver` does, as a method that calls its constructor.
pub(crate) fn new_builtin(env: &mut Environment, e: &Expr, bi: &BuiltIn) -> R<Option<Model>> {
    let class = env.eval_to_plain_text(&bi.target)?;
    if BEAN_MODEL_CLASSES.contains(&class.as_str()) {
        return Err(env.misc_error(
            Desc::new(format!("Bean Models cannot be instantiated using the ?{} built-in", bi.key))
                .blame(e, env.expr_location(e)),
        ));
    }
    let Some(constructor) = env.cfg.classes.get(&class).cloned() else {
        // `ClassUtil.forName` failing: `new _MiscTemplateException(e, env)`, no description of its own.
        return Err(env.misc_error(Desc::new(format!(
            "No error description was specified for this error; low-level message: \
             java.lang.ClassNotFoundException: {class}"
        ))));
    };
    Ok(Some(Rc::new(ConstructorFunction(constructor))))
}

/// `NewBI.ConstructorFunction`.
struct ConstructorFunction(Constructor);

impl TemplateModel for ConstructorFunction {
    fn class_name(&self) -> &str {
        "freemarker.core.NewBI$ConstructorFunction"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for ConstructorFunction {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        (self.0)(args).map(Some)
    }
}

/// The output format and auto-escaping policy a parser of a dynamic template or expression gets
/// (`_ParserConfigurationWithInheritedFormat`): the lexical ones where the built-in is, when the format differs.
fn inherited_parser_config(env: &Environment, parent: &TRef, bi: &BuiltIn) -> crate::parser::ParserConfig {
    let mut pc = (env.cfg.parser_config)(&parent.name);
    if let BuiltInBinding::OutputFormat(of, policy) = &bi.binding {
        if pc.output_format != *of {
            pc.output_format = of.clone();
            pc.auto_escaping_policy = *policy;
            // `_ParserConfigurationWithInheritedFormat.getRecognizeStandardFileExtensions()`.
            pc.recognize_standard_file_extensions = false;
        }
    }
    pc
}

/// `?interpret`: a string, or a sequence of the source and a name, made a template named
/// `<main template's name>-><name>` (incompatible_improvements below 2.3.26: the main template is the parent), parsed
/// with the parent's parser configuration, as a transform that includes it.
pub(crate) fn interpret_builtin(env: &mut Environment, e: &Expr, bi: &BuiltIn) -> R<Option<Model>> {
    let model = env.eval(&bi.target)?;
    let index = |i: &str| Expr {
        kind: ExprKind::DynamicKey {
            target: Box::new(bi.target.clone()),
            key: Box::new(Expr { kind: ExprKind::Number(i.into()), loc: bi.target.loc }),
        },
        loc: bi.target.loc,
    };
    let mut id = "anonymous_interpreted".to_string();
    let source = match &model {
        Some(m) if m.as_sequence().is_some() => {
            let size = m.as_sequence().unwrap().size().map_err(|er| env.model_error(er))?;
            if size > 1 {
                id = env.eval_to_plain_text(&index("1"))?;
            }
            env.eval_to_plain_text(&index("0"))?
        }
        Some(m) if m.as_scalar().is_some() => env.eval_to_plain_text(&bi.target)?,
        _ => {
            return Err(env.unexpected_type(
                "freemarker.core.UnexpectedTypeException",
                &bi.target,
                model.as_ref(),
                "sequence or string",
                vec![],
            ));
        }
    };
    // `getTemplate()` below 2.3.26: the template being included, the main one outside includes (from 2.3.22 always
    // the main one); `getCurrentTemplate()` from 2.3.26.
    let parent = match env.cfg.incompatible_improvements {
        v if v < 2_003_022 => env.include_parent.clone(),
        v if v < 2_003_026 => env.main_template(),
        _ => env.expr_template.clone(),
    };
    let pc = inherited_parser_config(env, &parent, bi);
    // A nameless template's name is `null` in FreeMarker.
    let parent_name = if parent.name.is_empty() { "nameless_template" } else { parent.name.as_str() };
    let name = format!("{parent_name}->{id}");
    let parsed = match crate::parser::parse(&source, Some(&name), &pc) {
        Ok(t) => t,
        Err(pe) => {
            return Err(env.misc_error(
                Desc::parts(vec![
                    format!("Template parsing with \"?{}\" has failed with this error:\n", bi.key),
                    BEGIN.into(),
                    pe.message(),
                    END.into(),
                    "\n\nThe failed expression:".into(),
                ])
                .blame(e, env.expr_location(e)),
            ));
        }
    };
    let template = LoadedTemplate::new(&name, parsed, &source);
    Ok(Some(Rc::new(TemplateProcessorModel { template, key: bi.key.clone() })))
}

/// `Interpret.TemplateProcessorModel`: `getWriter` includes the template (its output goes before the body's), and
/// the body passes through.
struct TemplateProcessorModel {
    template: TRef,
    key: String,
}

impl TemplateModel for TemplateProcessorModel {
    fn class_name(&self) -> &str {
        "freemarker.core.Interpret$TemplateProcessorModel"
    }
    fn as_transform(&self) -> Option<&dyn TransformModel> {
        Some(self)
    }
}

impl TransformModel for TemplateProcessorModel {
    fn transform(&self, call: &mut DirectiveCall<'_, '_>) -> Result<(), Flow> {
        match call.env.include_template(&self.template) {
            Ok(()) => {}
            Err(Flow::Error(inner)) => {
                // `new _TemplateModelException(e, "Template created with ...", e.getMessage())`; an unchecked
                // exception's `getMessage()` is its message too.
                let msg = format!(
                    "Template created with \"?{}\" has stopped with this error:\n{BEGIN}{}{END}",
                    self.key, inner.message
                );
                return Err(call.env.error("freemarker.core._TemplateModelException", Desc::new(msg)));
            }
            Err(other) => return Err(other),
        }
        if call.has_body() {
            call.render_body()?;
        }
        Ok(())
    }
}

/// `?eval`: the string parsed as an expression of the template the built-in is in (in parentheses, at line
/// [`crate::parser::RUNTIME_EVAL_LINE_DISPLACEMENT`]) and evaluated where the built-in is.
pub(crate) fn eval_builtin(env: &mut Environment, e: &Expr, bi: &BuiltIn) -> R<Option<Model>> {
    let s = env.eval_to_plain_text(&bi.target)?;
    let parent = env.expr_template.clone();
    let pc = inherited_parser_config(env, &parent, bi);
    let exp = match crate::parser::parse_eval_expression(&s, parent.source_name(), &pc) {
        Ok(x) => x,
        Err(pe) => {
            return Err(env.misc_error(
                Desc::parts(vec![
                    format!("Failed to \"?{}\" string with this error:\n", bi.key),
                    BEGIN.into(),
                    pe.message(),
                    END.into(),
                    "\n\nThe failing expression:".into(),
                ])
                .blame(e, env.expr_location(e)),
            ));
        }
    };
    // Kept for the environment's lifetime: models and errors may point into the expression.
    env.eval_exprs.push(Box::new(exp));
    let exp: *const Expr = &**env.eval_exprs.last().unwrap();
    match env.eval(unsafe { &*exp }) {
        Err(Flow::Error(inner)) if !inner.is_unchecked() => {
            // `new _MiscTemplateException(e, this, env, "Failed to ...")` meets the (cause, Object...) constructor:
            // the built-in and the environment become the description's first parts, and nothing is blamed.
            let msg = format!(
                "{}freemarker.core.Environment@{:x}Failed to \"?{}\" string with this error:\n{BEGIN}{}{END}\n\n\
                 The failing expression:",
                env.expr_location(e).1,
                (env as *const Environment as usize) & 0x7fff_ffff,
                bi.key,
                inner.description
            );
            Err(env.misc_error(Desc::new(msg)))
        }
        r => r,
    }
}

/// `?eval_json`: [`parse_json`].
pub(crate) fn eval_json_builtin(env: &mut Environment, e: &Expr, bi: &BuiltIn) -> R<Option<Model>> {
    let s = env.eval_to_plain_text(&bi.target)?;
    match parse_json(&s) {
        Ok(m) => Ok(m),
        Err(msg) => Err(env.misc_error(
            Desc::parts(vec![
                format!("Failed to \"?{}\" string with this error:\n", bi.key),
                BEGIN.into(),
                msg,
                END.into(),
                "\n\nThe failing expression:".into(),
            ])
            .blame(e, env.expr_location(e)),
        )),
    }
}

/// `JSONParser.parse`: JSON (plus JavaScript comments, and NBSP and BOM as white-space) as FTL values: strings,
/// numbers (`Integer` when they fit, else `Long`, else `BigDecimal`), booleans, `null` (missing), sequences and hashes
/// (insertion ordered); or the `JSONParseException` message, with the error location quoted.
pub fn parse_json(src: &str) -> Result<Option<Model>, String> {
    let src: Vec<u16> = src.encode_utf16().collect();
    let mut p = JsonParser { ln: src.len(), src, p: 0 };
    p.skip_ws()?;
    let result = p.consume_value(Some("Empty JSON (contains no value)"), Some(p.p))?;
    p.skip_ws()?;
    if p.p != p.ln {
        return Err(p.err("End-of-file was expected but found further non-whitespace characters."));
    }
    Ok(result)
}

const UNCLOSED_OBJECT: &str =
    "This {...} was still unclosed when the end of the file was reached. (Look for a missing \"}\")";
const UNCLOSED_ARRAY: &str =
    "This [...] was still unclosed when the end of the file was reached. (Look for a missing \"]\")";

struct JsonParser {
    src: Vec<u16>,
    ln: usize,
    p: usize,
}

/// `StringUtil.jQuote(char)`.
fn jquote_unit(c: u16) -> String {
    jquote(&String::from_utf16_lossy(&[c]))
}

fn is_digit(c: u16) -> bool {
    (b'0' as u16..=b'9' as u16).contains(&c)
}

fn is_identifier_start(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(crate::lexer::java_is_letter) || c == b'_' as u16 || c == b'$' as u16
}

fn is_e(c: u16) -> bool {
    c == b'e' as u16 || c == b'E' as u16
}

fn is_big_decimal_tail(c: u16) -> bool {
    c == b'.' as u16 || is_e(c) || is_digit(c)
}

impl JsonParser {
    fn at(&self, i: usize) -> u16 {
        self.src[i]
    }

    fn err(&self, msg: &str) -> String {
        source_code_error_message(msg, &self.src, self.p as i64)
    }

    fn err_at(&self, msg: &str, p: usize) -> String {
        source_code_error_message(msg, &self.src, p as i64)
    }

    fn consume_value(&mut self, eof_msg: Option<&str>, eof_pos: Option<usize>) -> Result<Option<Model>, String> {
        if self.p == self.ln {
            return Err(self.err_at(
                eof_msg.unwrap_or("A value was expected here, but end-of-file was reached."),
                eof_pos.unwrap_or(self.p),
            ));
        }
        if let Some(r) = self.try_string()? {
            return Ok(Some(r));
        }
        if let Some(r) = self.try_number()? {
            return Ok(Some(r));
        }
        if let Some(r) = self.try_object()? {
            return Ok(Some(r));
        }
        if let Some(r) = self.try_array()? {
            return Ok(Some(r));
        }
        if let Some(r) = self.try_true_false_null()? {
            return Ok(r);
        }
        if self.p < self.ln && self.at(self.p) == b'\'' as u16 {
            return Err(
                self.err("Unexpected apostrophe-quote character. JSON strings must be quoted with quotation mark.")
            );
        }
        Err(self.err(&format!(
            "Expected either the beginning of a (negative) number or the beginning of one of these: {{...}}, [...], \
             \"...\", true, false, null. Found character {} instead.",
            jquote_unit(self.at(self.p))
        )))
    }

    /// `Some(None)` is `null`.
    fn try_true_false_null(&mut self) -> Result<Option<Option<Model>>, String> {
        let start = self.p;
        if self.p < self.ln && is_identifier_start(self.at(self.p)) {
            self.p += 1;
            while self.p < self.ln && (is_identifier_start(self.at(self.p)) || is_digit(self.at(self.p))) {
                self.p += 1;
            }
        }
        if start == self.p {
            return Ok(None);
        }
        let keyword = String::from_utf16_lossy(&self.src[start..self.p]);
        match keyword.as_str() {
            "true" => Ok(Some(Some(BooleanValue::model(true)))),
            "false" => Ok(Some(Some(BooleanValue::model(false)))),
            "null" => Ok(Some(None)),
            _ => Err(self.err_at(
                &format!(
                    "Invalid JSON keyword: {}. Should be one of: true, false, null. If it meant to be a string then \
                     it must be quoted.",
                    jquote(&keyword)
                ),
                start,
            )),
        }
    }

    fn try_number(&mut self) -> Result<Option<Model>, String> {
        if self.p >= self.ln {
            return Ok(None);
        }
        let mut c = self.at(self.p);
        let negative = c == b'-' as u16;
        if !(negative || is_digit(c) || c == b'.' as u16) {
            return Ok(None);
        }
        let start = self.p;
        if negative {
            if self.p + 1 >= self.ln {
                return Err(self.err("Expected a digit after \"-\", but reached end-of-file."));
            }
            let la = self.at(self.p + 1);
            if !(is_digit(la) || la == b'.' as u16) {
                return Ok(None);
            }
            self.p += 1;
        }
        let mut long_sum: i64 = 0;
        let mut first_digit = true;
        loop {
            c = self.at(self.p);
            if !is_digit(c) {
                if c == b'.' as u16 && first_digit {
                    return Err(self.err("JSON doesn't allow numbers starting with \".\"."));
                }
                break;
            }
            let digit = (c - b'0' as u16) as i64;
            if long_sum == 0 {
                if !first_digit {
                    return Err(self.err_at("JSON doesn't allow superfluous leading 0-s.", self.p - 1));
                }
                long_sum = if negative { -digit } else { digit };
                self.p += 1;
            } else {
                let prev = long_sum;
                long_sum = long_sum.wrapping_mul(10).wrapping_add(if negative { -digit } else { digit });
                if !negative && prev > long_sum || negative && prev < long_sum {
                    break;
                }
                self.p += 1;
            }
            first_digit = false;
            if self.p >= self.ln {
                break;
            }
        }
        if self.p < self.ln && is_big_decimal_tail(c) {
            let mut last = c;
            self.p += 1;
            while self.p < self.ln {
                c = self.at(self.p);
                if is_big_decimal_tail(c) || ((c == b'+' as u16 || c == b'-' as u16) && is_e(last)) {
                    self.p += 1;
                } else {
                    break;
                }
                last = c;
            }
            let num = String::from_utf16_lossy(&self.src[start..self.p]);
            let Some(bd) = BigDecimal::parse(&num) else {
                return Err(self.err_at(&format!("Malformed number: {num}"), start));
            };
            let in_range = |lo: i64, hi: i64| {
                bd.cmp(&BigDecimal::from_i64(lo)).is_ge() && bd.cmp(&BigDecimal::from_i64(hi)).is_le()
            };
            let is_integer = !bd.strip_trailing_zeros().to_plain_string().contains('.');
            let n = if in_range(i32::MIN as i64, i32::MAX as i64) {
                if is_integer { Number::Int(bd.to_i64_wrapping() as i32) } else { Number::BigDecimal(bd) }
            } else if in_range(i64::MIN, i64::MAX) {
                if is_integer { Number::Long(bd.to_i64_wrapping()) } else { Number::BigDecimal(bd) }
            } else {
                Number::BigDecimal(bd)
            };
            return Ok(Some(SimpleNumber::model(n)));
        }
        let n = if long_sum <= i32::MAX as i64 && long_sum >= i32::MIN as i64 {
            Number::Int(long_sum as i32)
        } else {
            Number::Long(long_sum)
        };
        Ok(Some(SimpleNumber::model(n)))
    }

    fn try_string(&mut self) -> Result<Option<Model>, String> {
        let start = self.p;
        if !self.try_char(b'"') {
            return Ok(None);
        }
        let mut sb: Vec<u16> = Vec::new();
        while self.p < self.ln {
            let c = self.at(self.p);
            if c == b'"' as u16 {
                self.p += 1;
                return Ok(Some(SimpleScalar::model(String::from_utf16_lossy(&sb))));
            } else if c == b'\\' as u16 {
                self.p += 1;
                sb.push(self.consume_after_backslash()?);
            } else if c <= 0x1F {
                return Err(self.err(&format!(
                    "JSON doesn't allow unescaped control characters in string literals, but found character with \
                     code (decimal): {c}"
                )));
            } else {
                self.p += 1;
                sb.push(c);
            }
        }
        Err(self.err_at(
            "String literal was still unclosed when the end of the file was reached. (Look for missing or \
             accidentally escaped closing quotation mark.)",
            start,
        ))
    }

    fn try_array(&mut self) -> Result<Option<Model>, String> {
        let start = self.p;
        if !self.try_char(b'[') {
            return Ok(None);
        }
        self.skip_ws()?;
        if self.try_char(b']') {
            return Ok(Some(SimpleSequence::with_class(
                Vec::new(),
                "freemarker.template.utility.Constants$EmptySequenceModel",
            )));
        }
        let mut after_comma = false;
        let mut items = Vec::new();
        loop {
            self.skip_ws()?;
            let v = if after_comma {
                self.consume_value(None, None)?
            } else {
                self.consume_value(Some(UNCLOSED_ARRAY), Some(start))?
            };
            items.push(v);
            self.skip_ws()?;
            after_comma = true;
            if self.consume_char(b',', Some(b']'), Some(UNCLOSED_ARRAY), Some(start))? != b',' as u16 {
                break;
            }
        }
        Ok(Some(SimpleSequence::model(items)))
    }

    fn try_object(&mut self) -> Result<Option<Model>, String> {
        let start = self.p;
        if !self.try_char(b'{') {
            return Ok(None);
        }
        self.skip_ws()?;
        if self.try_char(b'}') {
            let h = SimpleHash { class: "freemarker.template.utility.Constants$EmptyHashModel", ..SimpleHash::new() };
            return Ok(Some(Rc::new(h)));
        }
        let mut after_comma = false;
        let mut map: IndexMap<String, Option<Model>> = IndexMap::new();
        loop {
            self.skip_ws()?;
            let key_start = self.p;
            let key = if after_comma {
                self.consume_value(None, None)?
            } else {
                self.consume_value(Some(UNCLOSED_OBJECT), Some(start))?
            };
            let key = match key.as_ref().and_then(|k| k.as_scalar()) {
                Some(s) => s.get_as_string().ok().flatten().unwrap_or_default(),
                None => {
                    return Err(self.err_at("Wrong key type. JSON only allows string keys inside {...}.", key_start));
                }
            };
            self.skip_ws()?;
            self.consume_char(b':', None, None, None)?;
            self.skip_ws()?;
            let v = self.consume_value(None, None)?;
            map.insert(key, v);
            self.skip_ws()?;
            after_comma = true;
            if self.consume_char(b',', Some(b'}'), Some(UNCLOSED_OBJECT), Some(start))? != b',' as u16 {
                break;
            }
        }
        let h = SimpleHash::new();
        *h.map.borrow_mut() = map;
        Ok(Some(Rc::new(h)))
    }

    fn consume_after_backslash(&mut self) -> Result<u16, String> {
        if self.p == self.ln {
            return Err(self.err("Reached the end of the file, but the escape is unclosed."));
        }
        let c = self.at(self.p);
        let r = match c as u8 {
            _ if c > 0x7f => None,
            b'"' | b'\\' | b'/' => Some(c),
            b'b' => Some(0x08),
            b'f' => Some(0x0c),
            b'n' => Some(b'\n' as u16),
            b'r' => Some(b'\r' as u16),
            b't' => Some(b'\t' as u16),
            b'u' => {
                self.p += 1;
                return self.consume_after_backslash_u();
            }
            _ => None,
        };
        match r {
            Some(r) => {
                self.p += 1;
                Ok(r)
            }
            None => Err(self.err(&format!("Unsupported escape: \\{}", String::from_utf16_lossy(&[c])))),
        }
    }

    fn consume_after_backslash_u(&mut self) -> Result<u16, String> {
        if self.p + 3 >= self.ln {
            return Err(self.err("\\u must be followed by exactly 4 hexadecimal digits"));
        }
        let hex = String::from_utf16_lossy(&self.src[self.p..self.p + 4]);
        // Integer.parseInt(hex, 16): an optional sign, then hexadecimal digits.
        let digits = hex.strip_prefix(['+', '-']).unwrap_or(&hex);
        match (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| i32::from_str_radix(&hex, 16).ok())
            .flatten()
        {
            Some(v) => {
                self.p += 4;
                Ok(v as u16)
            }
            None => Err(self.err(&format!(
                "\\u must be followed by exactly 4 hexadecimal digits, but was followed by {}.",
                jquote(&hex)
            ))),
        }
    }

    fn try_char(&mut self, c: u8) -> bool {
        if self.p < self.ln && self.at(self.p) == c as u16 {
            self.p += 1;
            true
        } else {
            false
        }
    }

    fn consume_char(
        &mut self,
        e1: u8,
        e2: Option<u8>,
        eof_hint: Option<&str>,
        eof_pos: Option<usize>,
    ) -> Result<u16, String> {
        let expected = || {
            let mut s = format!("Expected {}", jquote_unit(e1 as u16));
            if let Some(e2) = e2 {
                s.push_str(&format!(" or {}", jquote_unit(e2 as u16)));
            }
            s
        };
        if self.p >= self.ln {
            let msg = match eof_hint {
                Some(h) => h.to_string(),
                None => format!("{} character, but reached end-of-file. ", expected()),
            };
            return Err(self.err_at(&msg, eof_pos.unwrap_or(self.p)));
        }
        let c = self.at(self.p);
        if c == e1 as u16 || e2.is_some_and(|e2| c == e2 as u16) {
            self.p += 1;
            return Ok(c);
        }
        Err(self.err(&format!("{} character, but found {} instead.", expected(), jquote_unit(c))))
    }

    fn skip_ws(&mut self) -> Result<(), String> {
        loop {
            while self.p < self.ln && matches!(self.at(self.p), 0x20 | 0x09 | 0x0d | 0x0a | 0xa0 | 0xfeff) {
                self.p += 1;
            }
            if !self.skip_comment()? {
                return Ok(());
            }
        }
    }

    fn skip_comment(&mut self) -> Result<bool, String> {
        if self.p + 1 < self.ln && self.at(self.p) == b'/' as u16 {
            let c2 = self.at(self.p + 1);
            if c2 == b'/' as u16 {
                let mut eol = self.p + 2;
                while eol < self.ln && !matches!(self.at(eol), 0x0d | 0x0a) {
                    eol += 1;
                }
                self.p = eol;
                return Ok(true);
            } else if c2 == b'*' as u16 {
                let mut closer = self.p + 3;
                while closer < self.ln && !(self.at(closer - 1) == b'*' as u16 && self.at(closer) == b'/' as u16) {
                    closer += 1;
                }
                if closer >= self.ln {
                    return Err(self.err("Unclosed comment"));
                }
                self.p = closer + 1;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// `JSONParser.createSourceCodeErrorMessage`.
fn source_code_error_message(message: &str, src: &[u16], position: i64) -> String {
    const MAX_QUOTATION_LENGTH: usize = 50;
    let ln = src.len();
    let mut position = position.max(0) as usize;
    if position >= ln {
        return format!("{message}\nError location: At the end of text.");
    }
    let (mut row_begin, mut row, mut last) = (0usize, 1, 0u16);
    for (i, &c) in src.iter().enumerate().take(position + 1) {
        if last == 0x0a || (last == 0x0d && c != 0x0a) {
            row_begin = i;
            row += 1;
        }
        last = c;
    }
    let mut i = position;
    while i < ln {
        let c = src[i];
        if c == 0x0a || c == 0x0d {
            if c == 0x0a && i > 0 && src[i - 1] == 0x0d {
                i -= 1;
            }
            break;
        }
        i += 1;
    }
    let row_end = i as i64 - 1;
    if position as i64 > row_end + 1 {
        position = (row_end + 1) as usize;
    }
    let col = position - row_begin + 1;
    if row_begin as i64 > row_end {
        return format!(
            "{message}\nError location: line {row}, column {col}:\n(Can't show the line because it is empty.)"
        );
    }
    let mut s1 = expand_tabs(&src[row_begin..position], 8, 0);
    let ln1 = s1.len();
    let mut s2 = expand_tabs(&src[position..(row_end + 1) as usize], 8, ln1);
    let mut ln2 = s2.len();
    if ln1 + ln2 > MAX_QUOTATION_LENGTH {
        let new_ln2 = (ln2 as i64 - ((ln1 + ln2) as i64 - MAX_QUOTATION_LENGTH as i64)).max(6) as usize;
        if new_ln2 < ln2 {
            s2.truncate(new_ln2 - 3);
            s2.extend("...".encode_utf16());
            ln2 = new_ln2;
        }
        if ln1 + ln2 > MAX_QUOTATION_LENGTH {
            let mut t: Vec<u16> = "...".encode_utf16().collect();
            t.extend_from_slice(&s1[(ln1 + ln2) - MAX_QUOTATION_LENGTH + 3..]);
            s1 = t;
        }
    }
    format!(
        "{message}\nError location: line {row}, column {col}:\n{}{}\n{}^",
        String::from_utf16_lossy(&s1),
        String::from_utf16_lossy(&s2),
        " ".repeat(s1.len())
    )
}

/// `JSONParser.expandTabs`.
fn expand_tabs(s: &[u16], tab_width: usize, start_col: usize) -> Vec<u16> {
    let mut buf: Vec<u16> = Vec::with_capacity(s.len());
    for &c in s {
        if c == b'\t' as u16 {
            let col = buf.len() + start_col;
            for _ in 0..(tab_width * (1 + col / tab_width) - col) {
                buf.push(b' ' as u16);
            }
        } else {
            buf.push(c);
        }
    }
    buf
}
