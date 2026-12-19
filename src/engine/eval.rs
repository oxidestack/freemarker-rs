//! Expression evaluation (`Expression._eval` of every expression class), the coercions of `EvalUtil`, comparison,
//! arithmetic, and the models expressions create.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use crate::ast::{ArithmeticOp, ElementKind, Expr, ExprKind, OutputFormat, ParseTimeValue, RangeEnd, StringPart};
use crate::engine::error::{Desc, Tip};
use crate::engine::{Environment, Flow, R, StringOrMarkup, a_or_an, macro_of, namespace_of};
use crate::model::*;
use crate::number::{self, Number};

/// `CollectionAndSequence` (what `?keys`/`?values` return): both a collection and a sequence.
pub struct CollSeq {
    pub items: Vec<Option<Model>>,
    pub class: &'static str,
}

impl CollSeq {
    pub fn model(items: Vec<Option<Model>>) -> Model {
        Rc::new(CollSeq { items, class: "freemarker.core.CollectionAndSequence" })
    }
}

impl TemplateModel for CollSeq {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl SequenceModel for CollSeq {
    fn size(&self) -> ModelResult<usize> {
        Ok(self.items.len())
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        Ok(self.items.get(index).cloned().flatten())
    }
}

impl CollectionModel for CollSeq {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(self.items.clone())
    }
}

/// `DefaultToExpression.EMPTY_STRING_AND_SEQUENCE_AND_HASH`.
pub struct EmptyDefault;

impl TemplateModel for EmptyDefault {
    fn class_name(&self) -> &str {
        "freemarker.core.DefaultToExpression$EmptyStringAndSequenceAndHash"
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl ScalarModel for EmptyDefault {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(String::new()))
    }
}

impl SequenceModel for EmptyDefault {
    fn size(&self) -> ModelResult<usize> {
        Ok(0)
    }
    fn get(&self, _: usize) -> ModelResult<Option<Model>> {
        Ok(None)
    }
}

impl HashModel for EmptyDefault {
    fn get(&self, _: &str) -> ModelResult<Option<Model>> {
        Ok(None)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(true)
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(Vec::new()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(Vec::new()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(0))
    }
}

/// `BoundedRangeModel` / `NonListableRightUnboundedRangeModel` / `ListableRightUnboundedRangeModel`.
pub struct RangeModel {
    pub begin: i32,
    pub step: i32,
    /// `None`: right-unbounded.
    pub size: Option<usize>,
    pub right_adaptive: bool,
    pub affected_by_string_slicing_bug: bool,
    /// A right-unbounded range of template language version 2.3.21 or later: `ListableRightUnboundedRangeModel`, whose
    /// size is `Integer.MAX_VALUE`. It is also a `TemplateCollectionModel` in FreeMarker, an endless iterator; here it is
    /// a sequence only (what `#list` and the built-ins that prefer a collection read from it is the same), and the
    /// built-ins that refuse it as a collection check [`RangeModel::is_listable_right_unbounded`].
    pub listable: bool,
}

impl RangeModel {
    /// `instanceof RightUnboundedRangeModel` where the model is listable (`checkNotRightUnboundedNumericalRange`
    /// only fails for a `TemplateCollectionModel`).
    pub fn is_listable_right_unbounded(m: &Model) -> bool {
        m.as_any().and_then(|a| a.downcast_ref::<RangeModel>()).is_some_and(|r| r.size.is_none() && r.listable)
    }

    /// `size()`.
    fn len(&self) -> usize {
        match self.size {
            Some(n) => n,
            None if self.listable => i32::MAX as usize,
            None => 0,
        }
    }
}

impl TemplateModel for RangeModel {
    fn class_name(&self) -> &str {
        if self.size.is_some() {
            "freemarker.core.BoundedRangeModel"
        } else if self.listable {
            "freemarker.core.ListableRightUnboundedRangeModel"
        } else {
            "freemarker.core.NonListableRightUnboundedRangeModel"
        }
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl SequenceModel for RangeModel {
    /// A right-unbounded range is `NonListableRightUnboundedRangeModel` before 2.3.21: size 0; from 2.3.21
    /// `Integer.MAX_VALUE`.
    fn size(&self) -> ModelResult<usize> {
        Ok(self.len())
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        if index >= self.len() {
            return Err(ModelError::core(format!("Range item index {index} is out of bounds.")));
        }
        let v = self.begin as i64 + self.step as i64 * index as i64;
        Ok(Some(if v <= i32::MAX as i64 { SimpleNumber::model(v as i32) } else { SimpleNumber::model(v) }))
    }
}

/// `HashLiteral.SequenceHash` before incompatible_improvements 2.3.21: `?keys`/`?values` keep the literal's order and
/// repeated keys; lookups see the last value.
pub struct HashLiteralModel {
    pub keys: Vec<String>,
    /// `None`: a null value, which only classic-compatible mode lets in.
    pub values: Vec<Option<Model>>,
}

impl TemplateModel for HashLiteralModel {
    fn class_name(&self) -> &str {
        "freemarker.core.HashLiteral$SequenceHash"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for HashLiteralModel {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        Ok(self.keys.iter().rposition(|k| k == key).and_then(|i| self.values[i].clone()))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.keys.is_empty())
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(self.keys.iter().map(|k| SimpleScalar::model(k.clone())).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(Ok(self.values.clone()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.keys.len()))
    }
}

/// `AddConcatExpression.ConcatenatedHash(Ex)`: the right side's values win.
pub struct ConcatenatedHash {
    pub left: Model,
    pub right: Model,
    pub ex: bool,
}

impl TemplateModel for ConcatenatedHash {
    fn class_name(&self) -> &str {
        if self.ex {
            "freemarker.core.AddConcatExpression$ConcatenatedHashEx"
        } else {
            "freemarker.core.AddConcatExpression$ConcatenatedHash"
        }
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl ConcatenatedHash {
    fn key_list(&self) -> ModelResult<Vec<String>> {
        let mut out: Vec<String> = Vec::new();
        for side in [&self.left, &self.right] {
            if let Some(Ok(keys)) = side.as_hash().and_then(|h| h.keys()) {
                for k in keys {
                    if let Some(s) = k.as_scalar() {
                        let s = s.get_as_string()?.unwrap_or_default();
                        if !out.contains(&s) {
                            out.push(s);
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}

impl HashModel for ConcatenatedHash {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        if let Some(v) = self.right.as_hash().unwrap().get(key)? {
            return Ok(Some(v));
        }
        self.left.as_hash().unwrap().get(key)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.left.as_hash().unwrap().is_empty()? && self.right.as_hash().unwrap().is_empty()?)
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        if !self.ex {
            return None;
        }
        Some(self.key_list().map(|ks| ks.into_iter().map(SimpleScalar::model).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        if !self.ex {
            return None;
        }
        Some(self.key_list().and_then(|ks| ks.iter().map(|k| HashModel::get(self, k)).collect()))
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        if !self.ex {
            return None;
        }
        Some(self.key_list().map(|k| k.len()))
    }
}

/// `CMP_OP_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

impl CmpOp {
    pub fn from_symbol(op: &str) -> CmpOp {
        match op {
            "==" | "=" => CmpOp::Eq,
            "!=" => CmpOp::Ne,
            "<" | "lt" | "\\lt" | "&lt;" => CmpOp::Lt,
            ">" | "gt" | "\\gt" | "&gt;" => CmpOp::Gt,
            "<=" | "lte" | "\\lte" | "&lt;=" => CmpOp::Le,
            ">=" | "gte" | "\\gte" | "&gt;=" => CmpOp::Ge,
            _ => CmpOp::Eq,
        }
    }

    fn apply(self, c: Ordering) -> bool {
        match self {
            CmpOp::Eq => c == Ordering::Equal,
            CmpOp::Ne => c != Ordering::Equal,
            CmpOp::Lt => c == Ordering::Less,
            CmpOp::Gt => c == Ordering::Greater,
            CmpOp::Le => c != Ordering::Greater,
            CmpOp::Ge => c != Ordering::Less,
        }
    }

    /// `cmpOpToString`.
    fn name(self, op_string: Option<&str>) -> String {
        if let Some(s) = op_string {
            return s.to_string();
        }
        match self {
            CmpOp::Eq => "equals",
            CmpOp::Ne => "not-equals",
            CmpOp::Lt => "less-than",
            CmpOp::Gt => "greater-than",
            CmpOp::Le => "less-than-or-equals",
            CmpOp::Ge => "greater-than-or-equals",
        }
        .to_string()
    }
}

/// The order of the ASCII punctuation and symbols in the JDK's default collation rules
/// (`CollationRules.DEFAULTRULES`), which `Collator.getInstance(Locale.US)` uses.
const PUNCTUATION_ORDER: &str = "_,;:!?/.`^~'\"()[]{}@$*\\&#%+<=>|";

/// The en_US `java.text.Collator` (tertiary strength), approximated after the JDK's default rules: control
/// characters are ignorable; white-space and dashes only make a secondary difference; then punctuation and symbols
/// (in the rules' order, the ASCII ones) come before digits and letters; letters compare by base letter first (case
/// and accents ignored), then by accents, then lower case before upper case.
pub fn collator_compare(a: &str, b: &str) -> Ordering {
    use unicode_normalization::UnicodeNormalization;
    fn keys(s: &str) -> (Vec<(u8, u32)>, Vec<Vec<u32>>, Vec<u8>) {
        let mut primary = Vec::new();
        let mut secondary = Vec::new();
        let mut tertiary = Vec::new();
        for c in s.chars() {
            let u = c as u32;
            if (u < 0x20 && !matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')) || (0x7f..0xa0).contains(&u) {
                continue;
            }
            if c.is_whitespace() || matches!(c, '-' | '\u{ad}' | '\u{2010}'..='\u{2015}' | '\u{2212}') {
                secondary.push(vec![0, u]);
                continue;
            }
            let decomposed: Vec<char> = c.nfd().collect();
            let base = decomposed[0];
            let marks: Vec<u32> = decomposed[1..].iter().map(|&m| m as u32 + 1).collect();
            let lower = base.to_lowercase().next().unwrap_or(base);
            let (class, weight) = if base.is_alphabetic() {
                (3, lower as u32)
            } else if base.is_numeric() {
                (2, base as u32)
            } else if let Some(i) = PUNCTUATION_ORDER.find(base) {
                (1, i as u32)
            } else {
                (1, 0x100 + base as u32)
            };
            primary.push((class, weight));
            secondary.push(marks);
            tertiary.push(if base.is_uppercase() { 1 } else { 0 });
        }
        (primary, secondary, tertiary)
    }
    let (pa, sa, ta) = keys(a);
    let (pb, sb, tb) = keys(b);
    pa.cmp(&pb).then_with(|| sa.cmp(&sb)).then_with(|| ta.cmp(&tb))
}

impl<'c> Environment<'c> {
    /// `Expression.eval(env)`.
    pub fn eval(&mut self, e: &Expr) -> R<Option<Model>> {
        use ExprKind::*;
        Ok(match &e.kind {
            Number(s) => Some(SimpleNumber::model(number::engine::literal(s))),
            String { value, dynamic: None } => Some(SimpleScalar::model(value.clone())),
            String { dynamic: Some(parts), .. } => Some(self.eval_dynamic_string(parts, e)?),
            Boolean(b) => Some(BooleanValue::model(*b)),
            List(items) => {
                let mut v = Vec::with_capacity(items.len());
                for i in items {
                    let m = self.eval(i)?;
                    // `ListLiteral`: classic-compatible mode lets a null item in.
                    if m.is_none() && self.classic == 0 {
                        return Err(self.invalid_reference(i));
                    }
                    v.push(m);
                }
                Some(SimpleSequence::model(v))
            }
            Hash(entries) => {
                let mut keys = Vec::new();
                let mut values = Vec::new();
                for (k, v) in entries {
                    let key = self.eval_to_plain_text(k)?;
                    let val = match self.eval(v)? {
                        Some(x) => Some(x),
                        None if self.classic != 0 => None,
                        None => return Err(self.invalid_reference(v)),
                    };
                    keys.push(key);
                    values.push(val);
                }
                Some(Rc::new(HashLiteralModel { keys, values }))
            }
            Identifier(name) => self.get_variable(name)?,
            Parenthetical(x) => self.eval(x)?,
            Not(x) => Some(BooleanValue::model(!self.eval_to_boolean(x)?)),
            UnaryPlusMinus { exp, minus } => {
                let v = self.eval(exp)?;
                let Some(m) = v else { return Err(self.invalid_reference(exp)) };
                let Some(nm) = m.as_number() else {
                    return Err(self.unexpected_type(
                        "freemarker.core.NonNumericalException",
                        exp,
                        Some(&m),
                        "number",
                        vec![],
                    ));
                };
                if !*minus {
                    return Ok(Some(m.clone()));
                }
                let n = nm.get_as_number().map_err(|er| self.model_error(er))?;
                Some(SimpleNumber::model(negate(&n)))
            }
            AddConcat(l, r) => {
                let lv = self.eval(l)?;
                let rv = self.eval(r)?;
                Some(self.add_concat_values(lv, Some(l), rv, Some(r), None, Some(e))?)
            }
            Arithmetic { lhs, rhs, op } => {
                let a = self.eval_to_number(lhs)?;
                let b = self.eval_to_number(rhs)?;
                Some(SimpleNumber::model(self.arithmetic(*op, &a, &b, e)?))
            }
            Comparison { lhs, rhs, op } => {
                let cmp = CmpOp::from_symbol(op);
                let limit = size_counting_limit(lhs, cmp, rhs);
                if let Some(l) = limit {
                    self.size_limits.push(l);
                }
                let operands = self.eval(lhs).and_then(|lv| Ok((lv, self.eval(rhs)?)));
                if limit.is_some() {
                    self.size_limits.pop();
                }
                let (lv, rv) = operands?;
                Some(BooleanValue::model(self.compare(
                    lv.as_ref(),
                    Some(lhs),
                    cmp,
                    Some(op),
                    rv.as_ref(),
                    Some(rhs),
                    e,
                    false,
                    false,
                )?))
            }
            Range { lhs, rhs, end } => {
                let begin = self.eval_to_number(lhs)?.to_i32();
                match (end, rhs) {
                    // `getTemplateLanguageVersionAsInt(this) >= V_2_3_21`: the configuration's incompatible_improvements
                    // stands for the version of the template it parsed.
                    (RangeEnd::Unbound, _) | (_, None) => Some(Rc::new(RangeModel {
                        begin,
                        step: 1,
                        size: None,
                        right_adaptive: false,
                        affected_by_string_slicing_bug: false,
                        listable: self.cfg.incompatible_improvements >= 2_003_021,
                    })),
                    (end, Some(r)) => {
                        let rv = self.eval_to_number(r)?.to_i32();
                        let end_v = if *end == RangeEnd::SizeLimited { begin.wrapping_add(rv) } else { rv };
                        let inclusive = *end == RangeEnd::Inclusive;
                        let step = if begin <= end_v { 1 } else { -1 };
                        let size = (end_v as i64 - begin as i64).unsigned_abs() as usize + usize::from(inclusive);
                        Some(Rc::new(RangeModel {
                            begin,
                            step,
                            size: Some(size),
                            right_adaptive: *end == RangeEnd::SizeLimited,
                            affected_by_string_slicing_bug: inclusive,
                            listable: false,
                        }))
                    }
                }
            }
            And(l, r) => Some(BooleanValue::model(self.eval_to_boolean(l)? && self.eval_to_boolean(r)?)),
            Or(l, r) => Some(BooleanValue::model(self.eval_to_boolean(l)? || self.eval_to_boolean(r)?)),
            Dot { target, key } => {
                let t = self.eval(target)?;
                match &t {
                    Some(m) if m.as_hash().is_some() => {
                        m.as_hash().unwrap().get(key).map_err(|er| self.model_error(er))?
                    }
                    // `${noSuchVar.foo}` has printed nothing since FreeMarker 1.
                    None if self.classic != 0 => None,
                    _ => {
                        return Err(self.unexpected_type(
                            "freemarker.core.NonHashException",
                            target,
                            t.as_ref(),
                            "hash",
                            vec![],
                        ));
                    }
                }
            }
            DynamicKey { target, key } => self.dynamic_key(target, key)?,
            MethodCall { target, args } => self.method_call(target, args)?,
            BuiltIn(bi) => crate::engine::builtins::eval_builtin(self, e, bi)?,
            DefaultTo { lhs, rhs } => {
                let left = self.eval_tolerant(lhs)?;
                match left {
                    Some(v) => Some(v),
                    None => match rhs {
                        None => Some(Rc::new(EmptyDefault)),
                        Some(r) => self.eval(r)?,
                    },
                }
            }
            Exists(x) => Some(BooleanValue::model(self.eval_tolerant(x)?.is_some())),
            BuiltinVariable { name, parse_time_value } => self.builtin_variable(e, name, parse_time_value.as_ref())?,
            Lambda { .. } => {
                return Err(self.misc_error(
                    Desc::new("A lambda expression can only be used as the parameter of a built-in that supports it.")
                        .blame(e, self.expr_location(e)),
                ));
            }
        })
    }

    /// Evaluates the left side of `!`/`??`: an `InvalidReferenceException` of a parenthesized expression is null.
    pub(crate) fn eval_tolerant(&mut self, x: &Expr) -> R<Option<Model>> {
        if matches!(x.kind, ExprKind::Parenthetical(_)) {
            match self.eval(x) {
                Err(Flow::Error(e)) if e.class == "freemarker.core.InvalidReferenceException" => Ok(None),
                other => other,
            }
        } else {
            self.eval(x)
        }
    }

    fn eval_dynamic_string(&mut self, parts: &[StringPart], literal: &Expr) -> R<Model> {
        let mut plain: Option<String> = None;
        let mut markup: Option<MarkupOutput> = None;
        for p in parts {
            let part = match p {
                StringPart::Text(t) => StringOrMarkup::Str(t.clone()),
                StringPart::Interpolation(el) => match &el.kind {
                    ElementKind::Interpolation { exp, escaped, .. } => {
                        let x = if escaped.loc == exp.loc { exp } else { escaped };
                        let v = self.eval(x)?;
                        self.coerce_to_string_or_markup(v.as_ref(), x, "${...}")?
                    }
                    ElementKind::NumericalInterpolation { exp, format, .. } => {
                        let n = self.eval_to_number(exp)?;
                        let (min, max) = format.unwrap_or((0, 50));
                        StringOrMarkup::Str(crate::engine::numfmt::numerical(&n, min, max, &self.locale))
                    }
                    _ => unreachable!(),
                },
            };
            // `EvalUtil.concatMarkupOutputs(this, ...)`, blaming the string literal.
            let concat = |l: &MarkupOutput, r: &MarkupOutput| {
                crate::model::concat_markup_outputs(l, r)
                    .map_err(|m| self.misc_error(Desc::new(m).blame(literal, self.expr_location(literal))))
            };
            match (&markup, part) {
                (Some(mo), StringOrMarkup::Str(s)) => {
                    let part_mo = mo.format.from_plain_text_by_escaping(&s);
                    markup = Some(concat(mo, &part_mo)?);
                }
                (Some(mo), StringOrMarkup::Markup(p)) => markup = Some(concat(mo, &p)?),
                (None, StringOrMarkup::Str(s)) => plain.get_or_insert_with(String::new).push_str(&s),
                (None, StringOrMarkup::Markup(p)) => {
                    if let Some(pl) = plain.take() {
                        let left = p.format.from_plain_text_by_escaping(&pl);
                        markup = Some(concat(&left, &p)?);
                    } else {
                        markup = Some(p);
                    }
                }
            }
        }
        Ok(match markup {
            Some(m) => Rc::new(m),
            None => SimpleScalar::model(plain.unwrap_or_default()),
        })
    }

    fn builtin_variable(&mut self, e: &Expr, name: &str, ptv: Option<&ParseTimeValue>) -> R<Option<Model>> {
        if let Some(v) = ptv {
            return Ok(Some(match v {
                ParseTimeValue::String(s) => SimpleScalar::model(s.clone()),
                ParseTimeValue::Boolean(b) => BooleanValue::model(*b),
            }));
        }
        Ok(Some(match name {
            "namespace" => self.current_namespace() as Model,
            "main" => self.main_namespace() as Model,
            "globals" => Rc::new(GlobalsView {
                ns: self.global_namespace(),
                root: self.data_model(),
                shared: self.cfg.shared.clone(),
            }),
            "data_model" | "dataModel" => Rc::new(GlobalsView {
                ns: Rc::new(crate::engine::Namespace { vars: RefCell::new(indexmap::IndexMap::new()), template: None }),
                root: self.data_model(),
                shared: self.cfg.shared.clone(),
            }),
            "error" => SimpleScalar::model(self.current_recovered_error()?),
            "vars" => Rc::new(VarsView {
                locals: self
                    .locals
                    .iter()
                    .map(|l| match l {
                        crate::engine::Local::Iter(c) => crate::engine::Local::Iter(c.clone()),
                        crate::engine::Local::Vars(v) => crate::engine::Local::Vars(v.clone()),
                        crate::engine::Local::Lambda(v) => crate::engine::Local::Lambda(v.clone()),
                    })
                    .collect(),
                macro_ctx: self.macro_ctx.clone(),
                current_ns: self.current_namespace(),
                globals: GlobalsView {
                    ns: self.global_namespace(),
                    root: self.data_model(),
                    shared: self.cfg.shared.clone(),
                },
                fallback: self.cfg.fallback_on_null_loop_variable,
            }),
            // `new SimpleDate(new Date(), TemplateDateModel.DATETIME)`.
            "now" => SimpleDate::model(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
                DateType::DateTime,
            ),
            "lang" => SimpleScalar::model(self.locale.language()),
            "locale" => SimpleScalar::model(self.locale.to_string()),
            "locale_object" | "localeObject" => locale_bean(&self.locale),
            "time_zone" | "timeZone" => SimpleScalar::model(self.dates.borrow().time_zone.id()),
            "version" => SimpleScalar::model("2.3.32"),
            "incompatible_improvements" | "incompatibleImprovements" => {
                let v = self.cfg.incompatible_improvements;
                SimpleScalar::model(format!("{}.{}.{}", v / 1_000_000, v / 1000 % 1000, v % 1000))
            }
            // `SimpleScalar.newInstanceOrNull(getName())`: missing for a nameless template (named "" here).
            "current_template_name" | "currentTemplateName" => match self.current_template().name.as_str() {
                "" => return Ok(None),
                n => SimpleScalar::model(n),
            },
            "main_template_name" | "mainTemplateName" => match self.main_template().name.as_str() {
                "" => return Ok(None),
                n => SimpleScalar::model(n),
            },
            // getTemplate230() (the legacy parent, which #include, #import and #nested replace while they run), but at
            // incompatible_improvements 2.3.22 getTemplate(), which no longer follows them (the main template): the
            // bug 2.3.23 fixed and 2.3.22 deliberately keeps.
            "template_name" | "templateName" => {
                if (2_003_022..2_003_023).contains(&self.cfg.incompatible_improvements) {
                    SimpleScalar::model(self.main_template().name.clone())
                } else {
                    SimpleScalar::model(self.include_parent.name.clone())
                }
            }
            "output_encoding" | "outputEncoding" => match self.encodings.borrow().output_encoding.clone() {
                Some(c) => SimpleScalar::model(c),
                None => return Ok(None),
            },
            // `getURLEscapingCharset()`: the setting itself, not the effective charset.
            "url_escaping_charset" | "urlEscapingCharset" => match self.encodings.borrow().url_escaping_charset.clone()
            {
                Some(c) => SimpleScalar::model(c),
                None => return Ok(None),
            },
            // `getRequiredMacroContext(env).getArgsSpecialVariableValue()` (the parser allows `.args` only in a macro
            // or function that then computes it).
            "args" => match self.macro_ctx.as_ref().and_then(|c| c.args.borrow().clone()) {
                Some(a) => a,
                None => {
                    return Err(self.misc_error(
                        Desc::new("The \"args\" special variable wasn't initialized.").blame(e, self.expr_location(e)),
                    ));
                }
            },
            // `getCurrentVisitorNode()`: no `#visit` ever runs here (Keycloak puts no node in a data model).
            "node" | "current_node" | "currentNode" => return Ok(None),
            "locals" => match &self.macro_ctx {
                Some(ctx) => {
                    let h = SimpleHash::from_entries(
                        ctx.locals.borrow().iter().filter_map(|(k, v)| v.clone().map(|v| (k.clone(), v))),
                    );
                    Rc::new(h)
                }
                None => return Ok(None),
            },
            // `getRequiredMacroContext(env).callPlace.getTemplate().getName()`, "" for a nameless caller.
            "caller_template_name" | "callerTemplateName" => match &self.macro_ctx {
                Some(ctx) => SimpleScalar::model(ctx.caller_template.name.clone()),
                None => {
                    return Err(self.error(
                        "freemarker.template.TemplateException",
                        Desc::new(format!(
                            "Can't get .{name} here, as there's no macro or function (that's implemented in the \
                             template) call in context."
                        )),
                    ));
                }
            },
            "get_optional_template" | "getOptionalTemplate" => {
                crate::engine::optional_template::get_optional_template_method(name)
            }
            _ => {
                return Err(self.misc_error(
                    Desc::new(format!("The special variable .{name} is not supported by freemarker-rs yet."))
                        .blame(e, self.expr_location(e)),
                ));
            }
        }))
    }

    fn dynamic_key(&mut self, target: &Expr, key: &Expr) -> R<Option<Model>> {
        // The target may be a lazily generated result (`DynamicKeyName` enables it): an index walks its elements.
        let tm = match self.eval_listable(target)? {
            crate::engine::streams::Listable::Value(v) => v,
            crate::engine::streams::Listable::Lazy(mut l) => {
                let km = self.eval(key)?;
                let Some(km) = km else { return Err(self.invalid_reference(key)) };
                if let (Some(n), true) = (km.as_number(), l.is_sequence) {
                    let index = n.get_as_number().map_err(|e| self.model_error(e))?.to_i32();
                    if index < 0 {
                        return Ok(None);
                    }
                    let mut i = 0;
                    while self.lazy_has_next(&mut l)? {
                        let next = self.lazy_next(&mut l)?.flatten();
                        if i == index {
                            return Ok(next);
                        }
                        i += 1;
                    }
                    return Ok(None);
                }
                let tm = self.lazy_to_model(&mut l)?;
                return self.dynamic_key_of(tm, km, target, key);
            }
        };
        let Some(tm) = tm else {
            // Classic-compatible mode: `${noSuchVar['foo']}` is null.
            return if self.classic != 0 { Ok(None) } else { Err(self.invalid_reference(target)) };
        };
        let km = self.eval(key)?;
        let km = match km {
            Some(km) => km,
            None if self.classic != 0 => SimpleScalar::model(""),
            None => return Err(self.invalid_reference(key)),
        };
        self.dynamic_key_of(tm, km, target, key)
    }

    fn dynamic_key_of(&mut self, tm: Model, km: Model, target: &Expr, key: &Expr) -> R<Option<Model>> {
        if let Some(n) = km.as_number() {
            let index = n.get_as_number().map_err(|e| self.model_error(e))?.to_i32();
            if let Some(seq) = tm.as_sequence() {
                let size = seq.size().unwrap_or(usize::MAX);
                if index >= 0 && index as usize >= size {
                    return Ok(None);
                }
                if index < 0 {
                    if tm.as_any().is_some_and(|a| a.is::<RangeModel>()) {
                        return Err(
                            self.model_error(ModelError::core(format!("Range item index {index} is out of bounds.")))
                        );
                    }
                    return Err(self.misc_error(Desc::new(format!("Index {index} out of bounds for length {size}"))));
                }
                return seq.get(index as usize).map_err(|e| self.model_error(e));
            }
            let s = match self.coerce_to_plain_text_opt(&tm, target)? {
                Some(s) => s,
                None => {
                    let tip = if tm.as_hash().is_some() {
                        vec![Tip::Text(
                            "You had a numerical value inside the []. Currently that's only supported for sequences \
                             (lists) and strings. To get a Map item with a non-string key, use myMap?api.get(myKey)."
                                .into(),
                        )]
                    } else {
                        vec![]
                    };
                    return Err(self.unexpected_type(
                        "freemarker.core.UnexpectedTypeException",
                        target,
                        Some(&tm),
                        "sequence or string or something automatically convertible to string (number, date or boolean)",
                        tip,
                    ));
                }
            };
            let units: Vec<u16> = s.encode_utf16().collect();
            if index < 0 {
                return Err(self.misc_error(Desc::new(format!("Negative index not allowed: {index}"))));
            }
            if index as usize >= units.len() {
                return Err(self.misc_error(Desc::new(format!(
                    "String index out of range: The index was {index} (0-based), but the length of the string is \
                     only {}.",
                    units.len()
                ))));
            }
            let ch = std::string::String::from_utf16_lossy(&units[index as usize..index as usize + 1]);
            return Ok(Some(SimpleScalar::model(ch)));
        }
        if let Some(sc) = km.as_scalar() {
            let k = sc.get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default();
            if let Some(h) = tm.as_hash() {
                return h.get(&k).map_err(|e| self.model_error(e));
            }
            return Err(self.unexpected_type("freemarker.core.NonHashException", target, Some(&tm), "hash", vec![]));
        }
        if let Some(range) = km.as_any().and_then(|a| a.downcast_ref::<RangeModel>()) {
            let begin = range.begin;
            let step = range.step;
            let size = range.size;
            let slicing_bug = range.affected_by_string_slicing_bug;
            let right_adaptive = range.right_adaptive;
            return crate::engine::builtins::slice(
                self,
                target,
                key,
                &tm,
                begin,
                step,
                size,
                right_adaptive,
                slicing_bug,
            )
            .map(Some);
        }
        Err(self.unexpected_type(
            "freemarker.core.UnexpectedTypeException",
            key,
            Some(&km),
            "number, range, or string",
            vec![],
        ))
    }

    fn method_call(&mut self, target: &Expr, args: &[Expr]) -> R<Option<Model>> {
        if let ExprKind::BuiltIn(bi) = &target.kind
            && let Some(r) = crate::engine::builtins::direct_call_lazy_search(self, bi, args)?
        {
            return Ok(r);
        }
        let tm = self.eval(target)?;
        if let Some(m) = &tm {
            let m2 = m.clone();
            if let Some(em) = m2.as_any().and_then(|a| a.downcast_ref::<crate::engine::optional_template::EnvMethod>())
            {
                let mut a = Vec::with_capacity(args.len());
                for x in args {
                    a.push(self.eval(x)?);
                }
                return em.call(self, a);
            }
            if let Some(method) = m.as_method() {
                let mut a = Vec::with_capacity(args.len());
                if let Some(wa) = m2.as_any().and_then(|a| a.downcast_ref::<crate::engine::builtins::WithArgsMethod>())
                {
                    if method.wants_strings() {
                        for x in args {
                            a.push(Some(SimpleScalar::model(self.eval_to_plain_text(x)?)));
                        }
                    } else {
                        for x in args {
                            a.push(self.eval(x)?);
                        }
                    }
                    return wa.exec_in(self, a);
                }
                if method.wants_strings() {
                    for x in args {
                        a.push(Some(SimpleScalar::model(self.eval_to_plain_text(x)?)));
                    }
                } else {
                    for x in args {
                        a.push(self.eval(x)?);
                    }
                }
                let m2 = m.clone();
                return m2.as_method().unwrap().exec(a).map_err(|e| self.model_error(e));
            }
            if let Some(mac) = macro_of(m) {
                return self.invoke_function(mac, args);
            }
        }
        Err(self.unexpected_type(
            "freemarker.core.NonMethodException",
            target,
            tm.as_ref(),
            "method or function",
            vec![],
        ))
    }

    // ---- Coercions ----

    /// `Expression.evalToBoolean` / `EvalUtil.modelToBoolean`.
    pub fn eval_to_boolean(&mut self, x: &Expr) -> R<bool> {
        if let ExprKind::Range { .. } = x.kind {
            let fake: Model = Rc::new(RangeModel {
                begin: 0,
                step: 1,
                size: Some(0),
                right_adaptive: false,
                affected_by_string_slicing_bug: false,
                listable: false,
            });
            return Err(self.unexpected_type("freemarker.core.NonBooleanException", x, Some(&fake), "boolean", vec![]));
        }
        let v = self.eval(x)?;
        match &v {
            Some(m) => match m.as_boolean() {
                Some(b) => b.get_as_boolean().map_err(|e| self.model_error(e)),
                // `Expression.modelToBoolean` in classic-compatible mode: non-empty means true.
                None if self.classic != 0 => {
                    Ok(!crate::engine::builtins::is_empty(Some(m)).map_err(|e| self.model_error(e))?)
                }
                None => {
                    Err(self.unexpected_type("freemarker.core.NonBooleanException", x, v.as_ref(), "boolean", vec![]))
                }
            },
            None if self.classic != 0 => Ok(false),
            None => Err(self.invalid_reference(x)),
        }
    }

    /// `Expression.evalToNumber`.
    pub fn eval_to_number(&mut self, x: &Expr) -> R<Number> {
        let v = self.eval(x)?;
        self.model_to_number(v.as_ref(), x)
    }

    pub(crate) fn model_to_number(&self, v: Option<&Model>, x: &Expr) -> R<Number> {
        match v {
            Some(m) => match m.as_number() {
                Some(n) => n.get_as_number().map_err(|e| self.model_error(e)),
                None => Err(self.unexpected_type("freemarker.core.NonNumericalException", x, v, "number", vec![])),
            },
            None => Err(self.invalid_reference(x)),
        }
    }

    /// `Expression.evalAndCoerceToPlainText`.
    pub fn eval_to_plain_text(&mut self, x: &Expr) -> R<String> {
        let v = self.eval(x)?;
        self.coerce_to_plain_text(v.as_ref(), x)
    }

    /// `EvalUtil.coerceModelToPlainText`.
    pub(crate) fn coerce_to_plain_text(&self, v: Option<&Model>, x: &Expr) -> R<String> {
        let Some(m) = v else {
            // `coerceModelToTextualCommon`: null is "" in classic-compatible mode.
            return if self.classic != 0 { Ok(String::new()) } else { Err(self.invalid_reference(x)) };
        };
        if let Some(n) = m.as_number() {
            let n = n.get_as_number().map_err(|e| self.model_error(e))?;
            return self.format_number(&n, Some(x));
        }
        match self.coerce_textual_common(m, Some(x), false)? {
            Some(s) => Ok(s),
            None => Err(self.unexpected_type(
                "freemarker.core.NonStringException",
                x,
                v,
                "string or something automatically convertible to string (number, date or boolean)",
                vec![],
            )),
        }
    }

    fn coerce_to_plain_text_opt(&self, m: &Model, x: &Expr) -> R<Option<String>> {
        if let Some(n) = m.as_number() {
            let n = n.get_as_number().map_err(|e| self.model_error(e))?;
            return self.format_number(&n, Some(x)).map(Some);
        }
        self.coerce_textual_common(m, Some(x), false)
    }

    /// `coerceModelToTextualCommon` for a non-null, non-number model: `None` if not coercible.
    pub(crate) fn coerce_textual_common(&self, m: &Model, _x: Option<&Expr>, _tom: bool) -> R<Option<String>> {
        // (Dates come right after numbers in the `coerceModelTo...` methods, before `coerceModelToTextualCommon`.)
        if m.as_date().is_some() {
            return self.format_date(m, _x).map(Some);
        }
        if let Some(s) = m.as_scalar() {
            return s.get_as_string().map_err(|e| self.model_error(e)).map(|s| Some(s.unwrap_or_default()));
        }
        if let Some(b) = m.as_boolean() {
            let b = b.get_as_boolean().map_err(|e| self.model_error(e))?;
            // Classic-compatible mode: "true" or ""; mode 2 prints a `BeanModel`'s `toString()` (2.1's bean-wrapped
            // booleans were strings).
            return match self.classic {
                0 => self.format_boolean(b).map(Some),
                2 if m.bean_classic_string().is_some() => Ok(m.bean_classic_string()),
                _ => Ok(Some(if b { "true".into() } else { String::new() })),
            };
        }
        if self.classic != 0 {
            if let Some(s) = m.bean_classic_string() {
                return Ok(Some(s));
            }
        }
        Ok(None)
    }

    /// `Environment.formatDateToPlainText(tdm, exp, false)`: a date with the format the settings give its type.
    pub(crate) fn format_date(&self, m: &Model, x: Option<&Expr>) -> R<String> {
        use crate::engine::dates::{FormatError, malformed_setting_desc, unknown_type_desc};
        let d = m.as_date().unwrap();
        let millis = d.get_as_millis().map_err(|e| self.model_error(e))?;
        let t = d.date_type();
        let f = self.dates.borrow_mut().default_format(t, d.date_class());
        match f {
            Ok(f) => Ok(f.format(millis)),
            Err(FormatError::UnknownDateType) => {
                let b = x.map(|x| crate::engine::error::Blame::of(x, self.expr_location(x)));
                Err(self.error("freemarker.core._TemplateModelException", unknown_type_desc(b.as_ref())))
            }
            Err(FormatError::Invalid(reason)) => {
                let d = malformed_setting_desc(&self.dates.borrow(), t, &reason);
                Err(self.misc_error(d))
            }
            Err(FormatError::Unsupported(m)) => Err(self.misc_error(Desc::new(m))),
        }
    }

    /// `Environment.getTrueStringValue()` / `getFalseStringValue()` from the `boolean_format` setting: `None` for the
    /// legacy default "true,false", the c format's strings for "c" (every `CFormat` has "true" and "false"), else the
    /// two comma-separated values.
    pub(crate) fn true_and_false_strings(&self) -> Option<(String, String)> {
        let f = &self.boolean_format;
        if f == "true,false" {
            return None;
        }
        if f == "c" {
            return Some(("true".into(), "false".into()));
        }
        let (t, fl) = f.split_once(',').unwrap_or((f, ""));
        Some((t.to_string(), fl.to_string()))
    }

    /// `Environment.formatBoolean(value, fallbackToTrueFalse = false)`.
    pub(crate) fn format_boolean(&self, b: bool) -> R<String> {
        let Some((t, fl)) = self.true_and_false_strings() else {
            return Err(self.misc_error(
                Desc::new(
                    "Can't convert boolean to string automatically, because the \"boolean_format\" setting was \
                     \"true,false\", which is the legacy deprecated default, and we treat it as if no format was set. \
                     This is the default configuration; you should provide the format explicitly for each place where \
                     you print a boolean.",
                )
                .tip("Write something like myBool?string('yes', 'no') to specify boolean formatting in place.")
                .tip(Tip::Parts(vec![
                    "If you want \"true\"/\"false\" result as you are generating computer-language output (not for \
                     direct human consumption), then use \"?c\", like ${myBool?c}. (If you always generate \
                     computer-language output, then it's might be reasonable to set the \"boolean_format\" setting to \
                     \"c\" instead.)"
                        .into(),
                ]))
                .tip(
                    "If you need the same two values on most places, the programmers can set the \"boolean_format\" \
                     setting to something like \"yes,no\". However, then it will be easy to unwillingly format \
                     booleans like that.",
                ),
            ));
        };
        Ok(if b { t } else { fl })
    }

    /// `EvalUtil.coerceModelToStringOrMarkup` with `NonStringOrTemplateOutputException`.
    pub(crate) fn coerce_to_string_or_markup(&self, v: Option<&Model>, x: &Expr, _ctx: &str) -> R<StringOrMarkup> {
        let Some(m) = v else {
            return if self.classic != 0 {
                Ok(StringOrMarkup::Str(String::new()))
            } else {
                Err(self.invalid_reference(x))
            };
        };
        if let Some(n) = m.as_number() {
            let n = n.get_as_number().map_err(|e| self.model_error(e))?;
            return Ok(StringOrMarkup::Str(self.format_number(&n, Some(x))?));
        }
        if m.as_date().is_some() {
            return Ok(StringOrMarkup::Str(self.format_date(m, Some(x))?));
        }
        if let Some(mo) = m.as_markup() {
            return Ok(StringOrMarkup::Markup(mo.clone()));
        }
        match self.coerce_textual_common(m, Some(x), true)? {
            Some(s) => Ok(StringOrMarkup::Str(s)),
            None => Err(self.unexpected_type(
                "freemarker.core.NonStringOrTemplateOutputException",
                x,
                v,
                "string or something automatically convertible to string (number, date or boolean), or \"template \
                 output\" ",
                vec![],
            )),
        }
    }

    /// `AddConcatExpression._eval` on evaluated operands; `target_var` for `+=` (the left side is a variable).
    pub(crate) fn add_concat_values(
        &self,
        lv: Option<Model>,
        lx: Option<&Expr>,
        rv: Option<Model>,
        rx: Option<&Expr>,
        _target_var: Option<&str>,
        parent: Option<&Expr>,
    ) -> R<Model> {
        if let (Some(l), Some(r)) = (&lv, &rv) {
            if let (Some(a), Some(b)) = (l.as_number(), r.as_number()) {
                let a = a.get_as_number().map_err(|e| self.model_error(e))?;
                let b = b.get_as_number().map_err(|e| self.model_error(e))?;
                return number::engine::add(&a, &b).map(SimpleNumber::model).map_err(|m| self.misc_error(Desc::new(m)));
            }
            if let (Some(a), Some(b)) = (l.as_sequence(), r.as_sequence()) {
                let mut items = Vec::new();
                for s in [a, b] {
                    let n = s.size().map_err(|e| self.model_error(e))?;
                    for i in 0..n {
                        items.push(s.get(i).map_err(|e| self.model_error(e))?);
                    }
                }
                return Ok(SimpleSequence::with_class(
                    items,
                    "freemarker.core.AddConcatExpression$ConcatenatedSequence",
                ));
            }
        }
        let hash_possible =
            lv.as_ref().is_some_and(|l| l.as_hash().is_some()) && rv.as_ref().is_some_and(|r| r.as_hash().is_some());
        let concat_hashes = |l: &Model, r: &Model| -> Model {
            let lx = l.as_hash().unwrap();
            let rx = r.as_hash().unwrap();
            if lx.keys().is_some() && rx.keys().is_some() {
                if matches!(lx.size(), Some(Ok(0))) {
                    return r.clone();
                }
                if matches!(rx.size(), Some(Ok(0))) {
                    return l.clone();
                }
                Rc::new(ConcatenatedHash { left: l.clone(), right: r.clone(), ex: true })
            } else {
                Rc::new(ConcatenatedHash { left: l.clone(), right: r.clone(), ex: false })
            }
        };
        let left = match self.string_or_markup_or_none(lv.as_ref(), lx, hash_possible)? {
            Some(x) => x,
            None => return Ok(concat_hashes(lv.as_ref().unwrap(), rv.as_ref().unwrap())),
        };
        let right = match self.string_or_markup_or_none(rv.as_ref(), rx, hash_possible)? {
            Some(x) => x,
            None => return Ok(concat_hashes(lv.as_ref().unwrap(), rv.as_ref().unwrap())),
        };
        let (lmo, rmo) = match (left, right) {
            (StringOrMarkup::Str(a), StringOrMarkup::Str(b)) => return Ok(SimpleScalar::model(a + &b)),
            (StringOrMarkup::Str(a), StringOrMarkup::Markup(b)) => (b.format.from_plain_text_by_escaping(&a), b),
            (StringOrMarkup::Markup(a), StringOrMarkup::Str(b)) => {
                let bm = a.format.from_plain_text_by_escaping(&b);
                (a, bm)
            }
            (StringOrMarkup::Markup(a), StringOrMarkup::Markup(b)) => (a, b),
        };
        match crate::model::concat_markup_outputs(&lmo, &rmo) {
            Ok(mo) => Ok(Rc::new(mo)),
            Err(m) => Err(self.misc_error(match parent {
                Some(p) => Desc::new(m).blame(p, self.expr_location(p)),
                None => Desc::new(m),
            })),
        }
    }

    fn string_or_markup_or_none(
        &self,
        v: Option<&Model>,
        x: Option<&Expr>,
        none_on_mismatch: bool,
    ) -> R<Option<StringOrMarkup>> {
        let Some(m) = v else {
            if self.classic != 0 {
                return Ok(Some(StringOrMarkup::Str(String::new())));
            }
            return Err(match x {
                Some(x) => self.invalid_reference(x),
                None => self.error(
                    "freemarker.core.InvalidReferenceException",
                    Desc::new("Null/missing value (no more information available)"),
                ),
            });
        };
        if m.as_number().is_some()
            || m.as_date().is_some()
            || m.as_markup().is_some()
            || m.as_scalar().is_some()
            || m.as_boolean().is_some()
        {
            return match x {
                Some(x) => self.coerce_to_string_or_markup(v, x, "+").map(Some),
                None => {
                    if let Some(n) = m.as_number() {
                        let n = n.get_as_number().map_err(|e| self.model_error(e))?;
                        return Ok(Some(StringOrMarkup::Str(self.format_number(&n, None)?)));
                    }
                    if let Some(mo) = m.as_markup() {
                        return Ok(Some(StringOrMarkup::Markup(mo.clone())));
                    }
                    if let Some(s) = m.as_scalar() {
                        let s = s.get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default();
                        return Ok(Some(StringOrMarkup::Str(s)));
                    }
                    if m.as_date().is_some() {
                        return self.format_date(m, None).map(|s| Some(StringOrMarkup::Str(s)));
                    }
                    Ok(self.coerce_textual_common(m, None, false)?.map(StringOrMarkup::Str))
                }
            };
        }
        if self.classic != 0 {
            if let Some(s) = m.bean_classic_string() {
                return Ok(Some(StringOrMarkup::Str(s)));
            }
        }
        if none_on_mismatch {
            return Ok(None);
        }
        match x {
            Some(x) => Err(self.unexpected_type(
                "freemarker.core.NonStringOrTemplateOutputException",
                x,
                v,
                "string or something automatically convertible to string (number, date or boolean), or \"template \
                 output\" ",
                vec![],
            )),
            None => Err(self.misc_error(Desc::new(
                "Expecting string or something automatically convertible to string (number, date or boolean), or \
                 \"template output\"  value here",
            ))),
        }
    }

    /// `ArithmeticExpression._eval` with the BigDecimal engine.
    pub(crate) fn arithmetic(&self, op: ArithmeticOp, a: &Number, b: &Number, e: &Expr) -> R<Number> {
        let r = match op {
            ArithmeticOp::Subtraction => number::engine::subtract(a, b),
            ArithmeticOp::Multiplication => number::engine::multiply(a, b),
            ArithmeticOp::Division => number::engine::divide(a, b),
            ArithmeticOp::Modulo => number::engine::modulus(a, b),
        };
        let _ = e;
        r.map_err(|m| self.misc_error(Desc::new(format!("Arithmetic operation failed: {m}"))))
    }

    /// `EvalUtil.compare` for `#switch`/`#case`.
    pub(crate) fn compare_equals_for_switch(&mut self, searched: &Expr, cond: &Expr) -> R<bool> {
        let l = self.eval(searched)?;
        let r = self.eval(cond)?;
        self.compare(l.as_ref(), Some(searched), CmpOp::Eq, Some("case=="), r.as_ref(), Some(cond), cond, false, false)
    }

    /// `EvalUtil.compare(leftValue, leftExp, operator, operatorString, rightValue, rightExp, defaultBlamed, ...)`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn compare(
        &self,
        l: Option<&Model>,
        lx: Option<&Expr>,
        op: CmpOp,
        op_string: Option<&str>,
        r: Option<&Model>,
        rx: Option<&Expr>,
        default_blamed: &Expr,
        quote_operands: bool,
        type_mismatch_means_not_equal: bool,
    ) -> R<bool> {
        let blamed_desc =
            |d: Desc<'_>| -> Flow { self.misc_error(d.blame(default_blamed, self.expr_location(default_blamed))) };
        let empty: Model = SimpleScalar::model("");
        // Classic-compatible mode reads a null operand as "".
        let l = if l.is_none() && self.classic != 0 { Some(&empty) } else { l };
        let r = if r.is_none() && self.classic != 0 { Some(&empty) } else { r };
        let Some(l) = l else {
            return Err(match lx {
                Some(x) => self.invalid_reference(x),
                None => blamed_desc(Desc::new("The left operand of the comparison was undefined or null.")),
            });
        };
        let Some(r) = r else {
            return Err(match rx {
                Some(x) => self.invalid_reference(x),
                None => blamed_desc(Desc::new("The right operand of the comparison was undefined or null.")),
            });
        };
        let c = if let (Some(a), Some(b)) = (l.as_number(), r.as_number()) {
            let a = a.get_as_number().map_err(|e| self.model_error(e))?;
            let b = b.get_as_number().map_err(|e| self.model_error(e))?;
            a.compare(&b).map_err(|m| {
                blamed_desc(Desc::parts(vec!["Unexpected error while comparing two numbers: ".into(), m]))
            })?
        } else if let (Some(a), Some(b)) = (l.as_date(), r.as_date()) {
            let (ta, tb) = (a.date_type(), b.date_type());
            if ta == DateType::Unknown || tb == DateType::Unknown {
                let side = if ta == DateType::Unknown { "left" } else { "right" };
                return Err(blamed_desc(Desc::new(format!(
                    "The {side} value of the comparison is a date-like value where it's not known if it's a date \
                     (no time part), time, or date-time, and thus can't be used in a comparison."
                ))));
            }
            if ta != tb {
                return Err(blamed_desc(Desc::new(format!(
                    "Can't compare dates of different types. Left date type is {}, right date type is {}.",
                    date_type_name(ta),
                    date_type_name(tb)
                ))));
            }
            a.get_as_millis()
                .map_err(|e| self.model_error(e))?
                .cmp(&b.get_as_millis().map_err(|e| self.model_error(e))?)
        } else if let (Some(a), Some(b)) = (l.as_scalar(), r.as_scalar()) {
            if op != CmpOp::Eq && op != CmpOp::Ne {
                return Err(blamed_desc(Desc::parts(vec![
                    "Can't use operator \"".into(),
                    op.name(op_string),
                    "\" on string values.".into(),
                ])));
            }
            let a = a.get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default();
            let b = b.get_as_string().map_err(|e| self.model_error(e))?.unwrap_or_default();
            collator_compare(&a, &b)
        } else if let (Some(a), Some(b)) = (l.as_boolean(), r.as_boolean()) {
            if op != CmpOp::Eq && op != CmpOp::Ne {
                return Err(blamed_desc(Desc::parts(vec![
                    "Can't use operator \"".into(),
                    op.name(op_string),
                    "\" on boolean values.".into(),
                ])));
            }
            let a = a.get_as_boolean().map_err(|e| self.model_error(e))?;
            let b = b.get_as_boolean().map_err(|e| self.model_error(e))?;
            a.cmp(&b)
        } else if self.classic != 0 {
            // `leftExp.evalAndCoerceToPlainText(env)` on both sides, compared with the collator.
            let lx = lx.unwrap_or(default_blamed);
            let rx = rx.unwrap_or(default_blamed);
            let a = self.coerce_to_plain_text(Some(l), lx)?;
            let b = self.coerce_to_plain_text(Some(r), rx)?;
            collator_compare(&a, &b)
        } else {
            if type_mismatch_means_not_equal {
                if op == CmpOp::Eq {
                    return Ok(false);
                }
                if op == CmpOp::Ne {
                    return Ok(true);
                }
            }
            let mut parts = vec![
                "Can't compare values of these types. ".into(),
                "Allowed comparisons are between two numbers, two strings, two dates, or two booleans.\n".into(),
                "Left hand operand ".into(),
            ];
            if let (true, Some(x)) = (quote_operands, lx) {
                parts.push(format!("({}) value ", x.canonical_form()));
            }
            parts.push("is ".into());
            parts.push(a_or_an(&ftl_type_description(Some(l.as_ref()))));
            parts.push(".\n".into());
            parts.push("Right hand operand ".into());
            if let (true, Some(x)) = (quote_operands, rx) {
                parts.push(format!("({}) value ", x.canonical_form()));
            }
            parts.push("is ".into());
            parts.push(a_or_an(&ftl_type_description(Some(r.as_ref()))));
            parts.push(".".into());
            return Err(blamed_desc(Desc::parts(parts)));
        };
        Ok(op.apply(c))
    }
}

/// `ComparisonExpression`'s constructor: `x?size` compared with an integer literal gets a counting limit
/// (`sizeBI.setCountingLimit`), so a lazily generated target is only counted as far as the comparison needs.
fn size_counting_limit(lhs: &Expr, op: CmpOp, rhs: &Expr) -> Option<(*const Expr, usize)> {
    fn peel(x: &Expr) -> &Expr {
        match &x.kind {
            ExprKind::Parenthetical(i) => peel(i),
            _ => x,
        }
    }
    let is_size = |x: &Expr| matches!(&x.kind, ExprKind::BuiltIn(bi) if bi.key == "size");
    let literal = |x: &Expr| match &x.kind {
        // `NumberUtil.toIntExact`: integers only.
        ExprKind::Number(src) => src.parse::<i32>().ok(),
        _ => None,
    };
    let (l, r) = (peel(lhs), peel(rhs));
    let (size, n, op) = if is_size(l) {
        (l, literal(r)?, op)
    } else if is_size(r) {
        let mirrored = match op {
            CmpOp::Lt => CmpOp::Gt,
            CmpOp::Gt => CmpOp::Lt,
            CmpOp::Le => CmpOp::Ge,
            CmpOp::Ge => CmpOp::Le,
            o => o,
        };
        (r, literal(l)?, mirrored)
    } else {
        return None;
    };
    let limit = match op {
        CmpOp::Eq | CmpOp::Ne | CmpOp::Gt | CmpOp::Le => n as i64 + 1,
        CmpOp::Lt | CmpOp::Ge => n as i64,
    };
    Some((size as *const Expr, limit.max(0) as usize))
}

fn date_type_name(t: DateType) -> &'static str {
    match t {
        DateType::Unknown => "UNKNOWN",
        DateType::Time => "TIME",
        DateType::Date => "DATE",
        DateType::DateTime => "DATETIME",
    }
}

/// `UnaryPlusMinusExpression`: `ArithmeticEngine.CONSERVATIVE_ENGINE.multiply(-1, n)`.
fn negate(n: &Number) -> Number {
    match n {
        Number::Byte(v) => Number::Int(-(*v as i32)),
        Number::Short(v) => Number::Int(-(*v as i32)),
        Number::Int(v) => match v.checked_neg() {
            Some(x) => Number::Int(x),
            None => Number::Long(-(*v as i64)),
        },
        Number::Long(v) => match v.checked_neg() {
            Some(x) => Number::Long(x),
            None => Number::BigInteger(-num_bigint::BigInt::from(*v)),
        },
        Number::Float(v) => Number::Float(-v),
        Number::Double(v) => Number::Double(-v),
        Number::BigInteger(v) => Number::BigInteger(-v.clone()),
        Number::BigDecimal(v) => Number::BigDecimal(v.negate()),
    }
}

/// `.globals`.
struct GlobalsView {
    ns: Rc<crate::engine::Namespace>,
    root: Model,
    shared: indexmap::IndexMap<String, Model>,
}

impl TemplateModel for GlobalsView {
    fn class_name(&self) -> &str {
        "freemarker.core.Environment$4"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for GlobalsView {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        if let Some(v) = self.ns.get(key) {
            return Ok(Some(v));
        }
        if let Some(v) = self.root.as_hash().unwrap().get(key)? {
            return Ok(Some(v));
        }
        Ok(self.shared.get(key).cloned())
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

/// `.vars` (`BuiltinVariable.VarsHash`): `env.getVariable(key)` as of where `.vars` was evaluated.
struct VarsView {
    locals: Vec<crate::engine::Local>,
    macro_ctx: Option<Rc<crate::engine::MacroCtx>>,
    current_ns: Rc<crate::engine::Namespace>,
    globals: GlobalsView,
    /// `fallback_on_null_loop_variable`.
    fallback: bool,
}

impl TemplateModel for VarsView {
    fn class_name(&self) -> &str {
        "freemarker.core.BuiltinVariable$VarsHash"
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for VarsView {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        if let Some(v) = crate::engine::local_lookup(&self.locals, self.macro_ctx.as_ref(), key, self.fallback) {
            return Ok(v);
        }
        if let Some(v) = self.current_ns.get(key) {
            return Ok(Some(v));
        }
        self.globals.get(key)
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
}

#[allow(dead_code)]
fn unused(_: &RefCell<()>, _: OutputFormat) {
    let _ = namespace_of;
}

/// `.locale_object`: the `java.util.Locale` as `DefaultObjectWrapper` wraps it, a `StringModel`: a scalar of its
/// `toString()` and a hash of its methods. Of those, `toString()`, `getLanguage()`, `getCountry()` and `getVariant()`
/// are ported.
fn locale_bean(locale: &java_compat::text::Locale) -> Model {
    use crate::beans::{Bean, JClass, JavaValue};
    let (s, l, c, v) =
        (locale.to_string(), locale.language().to_string(), locale.country().to_string(), locale.variant().to_string());
    Bean::new("java.util.Locale", s.clone())
        .method("toString", &[], false, JClass::String, move |_| Ok(JavaValue::String(s.clone())))
        .getter("getLanguage", JClass::String, move || Ok(JavaValue::String(l.clone())))
        .getter("getCountry", JClass::String, move || Ok(JavaValue::String(c.clone())))
        .getter("getVariant", JClass::String, move || Ok(JavaValue::String(v.clone())))
        .model()
}
