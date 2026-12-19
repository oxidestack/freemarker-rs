//! The lambda built-ins `?filter`, `?map`, `?take_while` and `?drop_while` (`IntermediateStreamOperationLikeBuiltIn`)
//! and the lazily generated listables they return where the consuming construct allows it
//! (`enableLazilyGeneratedResult`): `#list`, `?join`, `?first`, `?size`, `?seq_contains`, `?seq_index_of`,
//! `?seq_last_index_of`, `?sequence`, `?min`/`?max`, `[index]` and another such built-in, through parentheses.
//!
//! A lazy result is a pipeline over its source that the consumer pulls one element at a time, as FreeMarker's
//! `LazilyGeneratedCollectionModel` iterators do: a transformation runs when its element is fetched (`?map`) or when
//! the next element is looked for (the filters prefetch on `hasNext()`), and its failure becomes a
//! `_TemplateModelException` "Failed to transform element" raised where the element is consumed. Anywhere else the
//! built-in runs eagerly into a `TemplateModelListSequence`, failures propagating as they are, and a listable that
//! is not a sequence is refused.

use std::rc::Rc;

use crate::ast::{BuiltIn, Expr, ExprKind};
use crate::engine::error::Desc;
use crate::engine::{Environment, Flow, Local, MacroModel, R, a_or_an, macro_of};
use crate::model::*;

/// Which of the built-ins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Op {
    Filter,
    Map,
    TakeWhile,
    DropWhile,
}

impl Op {
    fn of(key: &str) -> Option<Op> {
        Some(match key {
            "filter" => Op::Filter,
            "map" => Op::Map,
            "take_while" | "takeWhile" => Op::TakeWhile,
            "drop_while" | "dropWhile" => Op::DropWhile,
            _ => return None,
        })
    }
}

/// `ElementTransformer`.
enum Transformer<'e> {
    /// `LocalLambdaElementTransformer`: the parameter name and the body.
    Lambda(&'e str, &'e Expr),
    /// `MethodElementTransformer`.
    Method(Model),
    /// `FunctionElementTransformer`.
    Function(Rc<MacroModel>),
}

struct Stage<'e> {
    op: Op,
    transformer: Transformer<'e>,
    /// The parameter expression, which errors blame.
    exp: &'e Expr,
    /// Whether a failure of this stage's transformation is wrapped ("Failed to transform element"): the lazy
    /// iterators wrap, the eager loop doesn't.
    wrap: bool,
    /// The filters' prefetched element: `Some(None)` is the end.
    prefetched: Option<Option<Option<Model>>>,
    /// `?drop_while`: still dropping.
    dropping: bool,
    /// `?take_while`: a non-matching element was reached.
    ended: bool,
}

/// Where the pipeline's elements come from.
enum Source {
    /// `LazySequenceIterator`: `get(i)` for `i < size()`.
    Sequence(Model, usize, usize),
    /// A collection's iterator.
    Items(std::vec::IntoIter<Option<Model>>),
}

/// A lazily generated listable (`LazilyGeneratedCollectionModel`) being consumed.
pub(crate) struct Lazy<'e> {
    source: Source,
    /// `isSequence()`: the source is a sequence.
    pub is_sequence: bool,
    /// The size a `TemplateCollectionModelEx` result knows without generating its elements (`?map` over a sequence
    /// or an extended collection: `LazilyGeneratedCollectionModelWithSameSize*`).
    pub known_size: Option<usize>,
    stages: Vec<Stage<'e>>,
}

/// What a construct that enables lazily generated results gets from its operand.
pub(crate) enum Listable<'e> {
    Value(Option<Model>),
    Lazy(Lazy<'e>),
}

/// The lambda built-in `x` is (through parentheses), if it is one.
pub(crate) fn stream_builtin(x: &Expr) -> Option<(&Expr, &BuiltIn, Op)> {
    match &x.kind {
        ExprKind::Parenthetical(inner) => stream_builtin(inner),
        ExprKind::BuiltIn(bi) => Op::of(&bi.key).filter(|_| bi.args.is_some()).map(|op| (x, &**bi, op)),
        _ => None,
    }
}

impl<'c> Environment<'c> {
    /// Evaluates `x` where a lazily generated result is allowed.
    pub(crate) fn eval_listable<'e>(&mut self, x: &'e Expr) -> R<Listable<'e>> {
        match stream_builtin(x) {
            Some((e, bi, op)) => Ok(Listable::Lazy(self.build(e, bi, op, true)?)),
            None => Ok(Listable::Value(self.eval(x)?)),
        }
    }

    /// The lambda built-in where a lazily generated result is not allowed: the elements in a
    /// `TemplateModelListSequence`.
    pub(crate) fn eval_stream_eagerly(&mut self, e: &Expr, bi: &BuiltIn) -> R<Option<Model>> {
        let op = Op::of(&bi.key).expect("a lambda built-in");
        let mut lazy = self.build(e, bi, op, false)?;
        if !lazy.is_sequence {
            return Err(self.misc_error(
                Desc::parts(vec![
                    "The result is a listable value with lazy transformation(s) applied on it, but it's not an FTL \
                     sequence (it's not a List-like value, but an Iterator-like value). The place doesn't support \
                     such values due to technical limitations. So either pass it to a construct that supports such \
                     values (like "
                        .into(),
                    "<#list transformedListable as x>".into(),
                    "), or, if you know that you don't have too many elements, use transformedListable?sequence to \
                     allow it to be treated as an FTL sequence."
                        .into(),
                ])
                .blame(e, self.expr_location(e)),
            ));
        }
        let items = self.lazy_collect(&mut lazy)?;
        Ok(Some(SimpleSequence::with_class(items, "freemarker.template.TemplateModelListSequence")))
    }

    /// `IntermediateStreamOperationLikeBuiltIn._eval`: the target (itself allowed to be lazy), then the element
    /// transformer; `lazy` says whether this stage's failures are wrapped.
    fn build<'e>(&mut self, e: &'e Expr, bi: &'e BuiltIn, op: Op, lazy: bool) -> R<Lazy<'e>> {
        let _ = e;
        let mut pipeline = match self.eval_listable(&bi.target)? {
            Listable::Lazy(l) => l,
            Listable::Value(v) => {
                let Some(m) = v.as_ref() else {
                    return Err(self.unexpected_type(
                        "freemarker.core.NonSequenceOrCollectionException",
                        &bi.target,
                        None,
                        "sequence or collection",
                        vec![],
                    ));
                };
                if let Some(c) = m.as_collection() {
                    let known_size = match c.size() {
                        Some(n) => Some(n.map_err(|er| self.model_error(er))?),
                        None => None,
                    };
                    let items = c.items().map_err(|er| self.model_error(er))?;
                    Lazy {
                        source: Source::Items(items.into_iter()),
                        is_sequence: m.as_sequence().is_some(),
                        known_size,
                        stages: Vec::new(),
                    }
                } else if let Some(s) = m.as_sequence() {
                    let n = s.size().map_err(|er| self.model_error(er))?;
                    Lazy {
                        source: Source::Sequence(m.clone(), 0, n),
                        is_sequence: true,
                        known_size: Some(n),
                        stages: Vec::new(),
                    }
                } else {
                    return Err(self.unexpected_type(
                        "freemarker.core.NonSequenceOrCollectionException",
                        &bi.target,
                        v.as_ref(),
                        "sequence or collection",
                        vec![],
                    ));
                }
            }
        };
        let exp = &bi.args.as_ref().unwrap()[0];
        let transformer = match &exp.kind {
            ExprKind::Lambda { params, body, .. } => Transformer::Lambda(&params[0].0, body),
            _ => {
                let v = self.eval(exp)?;
                match &v {
                    Some(m) if m.as_method().is_some() => Transformer::Method(m.clone()),
                    Some(m) if macro_of(m).is_some() => Transformer::Function(macro_of(m).unwrap()),
                    _ => {
                        return Err(self.unexpected_type(
                            "freemarker.core.NonMethodException",
                            exp,
                            v.as_ref(),
                            "method or function or lambda expression",
                            vec![],
                        ));
                    }
                }
            }
        };
        if op != Op::Map {
            pipeline.known_size = None;
        }
        pipeline.stages.push(Stage {
            op,
            transformer,
            exp,
            wrap: lazy,
            prefetched: None,
            dropping: true,
            ended: false,
        });
        Ok(pipeline)
    }

    /// `next()` of the pipeline; `None` at the end.
    pub(crate) fn lazy_next(&mut self, l: &mut Lazy) -> R<Option<Option<Model>>> {
        let n = l.stages.len();
        self.pull(l, n)
    }

    /// `hasNext()` of the pipeline: the filters look for their next element, `?map` asks its source.
    pub(crate) fn lazy_has_next(&mut self, l: &mut Lazy) -> R<bool> {
        let n = l.stages.len();
        self.has_next(l, n)
    }

    /// Every remaining element, as `while (hasNext()) next()` fetches them.
    pub(crate) fn lazy_collect(&mut self, l: &mut Lazy) -> R<Vec<Option<Model>>> {
        let mut v = Vec::new();
        while self.lazy_has_next(l)? {
            match self.lazy_next(l)? {
                Some(x) => v.push(x),
                None => break,
            }
        }
        Ok(v)
    }

    fn has_next(&mut self, l: &mut Lazy, level: usize) -> R<bool> {
        if level == 0 {
            return Ok(match &mut l.source {
                Source::Sequence(_, i, n) => *i < *n,
                Source::Items(it) => it.len() > 0,
            });
        }
        if l.stages[level - 1].op == Op::Map {
            return self.has_next(l, level - 1);
        }
        self.prefetch(l, level)?;
        Ok(matches!(l.stages[level - 1].prefetched, Some(Some(_))))
    }

    fn pull(&mut self, l: &mut Lazy, level: usize) -> R<Option<Option<Model>>> {
        if level == 0 {
            return match &mut l.source {
                Source::Sequence(m, i, n) => {
                    if *i >= *n {
                        return Ok(None);
                    }
                    let item = m.as_sequence().unwrap().get(*i).map_err(|er| self.model_error(er))?;
                    *i += 1;
                    Ok(Some(item))
                }
                Source::Items(it) => Ok(it.next()),
            };
        }
        if l.stages[level - 1].op == Op::Map {
            let Some(item) = self.pull(l, level - 1)? else { return Ok(None) };
            let st = &l.stages[level - 1];
            let r = self.transform(st, item).and_then(|t| match t {
                Some(t) => Ok(t),
                None => Err(self.error(
                    "freemarker.core._TemplateModelException",
                    Desc::new("The element mapper function has returned no return value (has returned null).")
                        .blame(st.exp, self.expr_location(st.exp)),
                )),
            });
            return match r {
                Ok(t) => Ok(Some(Some(t))),
                Err(er) => Err(self.wrap(st.wrap, er)),
            };
        }
        self.prefetch(l, level)?;
        let p = l.stages[level - 1].prefetched.take().unwrap();
        if p.is_none() {
            // The end stays known.
            l.stages[level - 1].prefetched = Some(None);
        }
        Ok(p)
    }

    /// `ensurePrefetchDone()` of the filter-like stage at `level`.
    fn prefetch(&mut self, l: &mut Lazy, level: usize) -> R<()> {
        if l.stages[level - 1].prefetched.is_some() {
            return Ok(());
        }
        let found = loop {
            let st = &l.stages[level - 1];
            if st.op == Op::TakeWhile && st.ended {
                break None;
            }
            if st.op == Op::DropWhile && !st.dropping {
                // After the first kept element the rest passes through untested.
                break self.pull(l, level - 1)?;
            }
            let Some(item) = self.pull(l, level - 1)? else { break None };
            let st = &l.stages[level - 1];
            let matched = match self.element_matches(st, item.clone()) {
                Ok(b) => b,
                Err(er) => return Err(self.wrap(st.wrap, er)),
            };
            match st.op {
                Op::Filter if matched => break Some(item),
                Op::Filter => {}
                Op::TakeWhile if matched => break Some(item),
                Op::TakeWhile => {
                    l.stages[level - 1].ended = true;
                    break None;
                }
                Op::DropWhile if matched => {}
                Op::DropWhile => {
                    l.stages[level - 1].dropping = false;
                    break Some(item);
                }
                Op::Map => unreachable!(),
            }
        };
        l.stages[level - 1].prefetched = Some(found);
        Ok(())
    }

    fn wrap(&self, wrap: bool, er: Flow) -> Flow {
        if !wrap || !matches!(er, Flow::Error(_)) {
            return er;
        }
        // `new _TemplateModelException(e, env, "Failed to transform element")`: the cause isn't in the message.
        self.error("freemarker.core._TemplateModelException", Desc::new("Failed to transform element"))
    }

    /// `ElementTransformer.transformElement`.
    fn transform(&mut self, st: &Stage, element: Option<Model>) -> R<Option<Model>> {
        match &st.transformer {
            Transformer::Lambda(param, body) => {
                self.locals.push(Local::Lambda(Rc::new((param.to_string(), element))));
                let r = self.eval(body);
                self.locals.pop();
                r
            }
            Transformer::Method(m) => m.as_method().unwrap().exec(vec![element]).map_err(|er| self.model_error(er)),
            Transformer::Function(f) => self.invoke_function_with_values(f.clone(), vec![element]),
        }
    }

    /// `FilterLikeBI.elementMatches`.
    fn element_matches(&mut self, st: &Stage, element: Option<Model>) -> R<bool> {
        let t = self.transform(st, element)?;
        match &t {
            Some(m) if m.as_boolean().is_some() => {
                m.as_boolean().unwrap().get_as_boolean().map_err(|er| self.model_error(er))
            }
            None => Err(self.error(
                "freemarker.core._TemplateModelException",
                Desc::new("The filter expression has returned no value (has returned null), rather than a boolean.")
                    .blame(st.exp, self.expr_location(st.exp)),
            )),
            Some(m) => Err(self.error(
                "freemarker.core._TemplateModelException",
                Desc::parts(vec![
                    "The filter expression had to return a boolean value, but it returned ".into(),
                    a_or_an(&ftl_type_description(Some(m.as_ref()))),
                    " instead.".into(),
                ])
                .blame(st.exp, self.expr_location(st.exp)),
            )),
        }
    }

    /// A lazy result for a place that needs a model of it: its elements, generated now, in a collection that
    /// describes itself as the `LazilyGeneratedCollectionModel` would.
    pub(crate) fn lazy_to_model(&mut self, l: &mut Lazy) -> R<Model> {
        let ex = l.known_size.is_some();
        let class = if !ex {
            "freemarker.core.LazilyGeneratedCollectionModelWithUnknownSize"
        } else if l.is_sequence && matches!(l.source, Source::Sequence(..)) {
            "freemarker.core.LazilyGeneratedCollectionModelWithSameSizeSeq"
        } else {
            "freemarker.core.LazilyGeneratedCollectionModelWithSameSizeCollEx"
        };
        let items = self.lazy_collect(l)?;
        Ok(Rc::new(LazyResult { items, class, ex, is_sequence: l.is_sequence }))
    }
}

/// A lazily generated listable whose elements were generated (see [`Environment::lazy_to_model`]).
struct LazyResult {
    items: Vec<Option<Model>>,
    class: &'static str,
    ex: bool,
    is_sequence: bool,
}

impl TemplateModel for LazyResult {
    fn class_name(&self) -> &str {
        self.class
    }
    /// `ClassUtil.getPrimaryTemplateModelInterface`: a lazily generated sequence is described as a sequence first.
    fn primary_type_name(&self) -> Option<&str> {
        if self.is_sequence { Some("sequence") } else { None }
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl CollectionModel for LazyResult {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        Ok(self.items.clone())
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        if self.ex { Some(Ok(self.items.len())) } else { None }
    }
}
