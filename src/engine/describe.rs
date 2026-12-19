//! What error messages say about the tree: `TemplateElement.getDescription()` (`dump(false)`), the node type
//! symbols, and the `getParameterValue`/`getParameterRole` pairs `_ErrorDescriptionBuilder.findBlaming` searches.

use crate::ast::{
    ArithmeticOp, AssignOp, ConditionKind, Element, ElementKind, Expr, ExprKind, RangeEnd, Scope, StringPart,
    backslash_escape_identifier, ftl_quote,
};
use crate::lexer::jquote;

/// `Assignment.getDirectiveName(scope)`.
pub fn scope_directive(scope: Scope) -> &'static str {
    match scope {
        Scope::Namespace => "#assign",
        Scope::Global => "#global",
        Scope::Local => "#local",
    }
}

/// `_CoreStringUtils.toFTLTopLevelTragetIdentifier`.
pub fn target_identifier(name: &str) -> String {
    let mut chars = name.chars();
    let ok = match chars.next() {
        None => false,
        Some(c) => {
            (c.is_alphabetic() || c == '_' || c == '$' || c == '@')
                && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '@')
        }
    };
    if ok { name.to_string() } else { ftl_quote(name) }
}

/// `_MessageUtil.appendExpressionAsUntearable`.
pub fn untearable(e: &Expr) -> String {
    let no_paren = matches!(
        e.kind,
        ExprKind::Number(_)
            | ExprKind::String { .. }
            | ExprKind::Boolean(_)
            | ExprKind::List(_)
            | ExprKind::Hash(_)
            | ExprKind::Identifier(_)
            | ExprKind::Dot { .. }
            | ExprKind::DynamicKey { .. }
            | ExprKind::MethodCall { .. }
            | ExprKind::BuiltIn(_)
            | ExprKind::Exists(_)
            | ExprKind::Parenthetical(_)
    );
    if no_paren { e.canonical_form() } else { format!("({})", e.canonical_form()) }
}

/// Named arguments in source order (`MiscUtil.sortMapOfExpressions`).
pub fn sorted_named_args(args: &[(String, Expr)]) -> Vec<&(String, Expr)> {
    let mut v: Vec<&(String, Expr)> = args.iter().collect();
    v.sort_by_key(|(_, e)| (e.loc.begin_line, e.loc.begin_column));
    v
}

/// `getNodeTypeSymbol()` of an element.
pub fn element_symbol(e: &Element) -> String {
    use ElementKind::*;
    match &e.kind {
        Text { .. } => "#text".into(),
        Interpolation { .. } => "${...}".into(),
        NumericalInterpolation { .. } => "#{...}".into(),
        If => "#if".into(),
        Conditional { kind, .. } => match kind {
            ConditionKind::If => "#if",
            ConditionKind::ElseIf => "#elseif",
            ConditionKind::Else => "#else",
        }
        .into(),
        Attempt => "#attempt".into(),
        Recover => "#recover".into(),
        List { for_each, .. } => if *for_each { "#foreach" } else { "#list" }.into(),
        ListElseContainer => "#list".into(),
        ElseOfList => "#else".into(),
        Items { .. } => "#items".into(),
        Sep => "#sep".into(),
        Visit { .. } => "#visit".into(),
        Recurse { .. } => "#recurse".into(),
        Fallback => "#fallback".into(),
        Break => "#break".into(),
        Continue => "#continue".into(),
        Return(_) => "#return".into(),
        Stop(_) => "#stop".into(),
        Nested(_) => "#nested".into(),
        Flush => "#flush".into(),
        Trim { left, right } => match (left, right) {
            (true, true) => "#t",
            (true, false) => "#lt",
            (false, true) => "#rt",
            (false, false) => "#nt",
        }
        .into(),
        Assignment { scope, .. } | AssignmentInstruction { scope, .. } | BlockAssignment { scope, .. } => {
            scope_directive(*scope).into()
        }
        Include { .. } => "#include".into(),
        Import { .. } => "#import".into(),
        Macro { function, .. } => if *function { "#function" } else { "#macro" }.into(),
        Compress => "#compress".into(),
        UnifiedCall { .. } => "@".into(),
        Comment(_) => "#--...--".into(),
        Transform { .. } => "#transform".into(),
        Switch { .. } => "#switch".into(),
        Case { condition } => if condition.is_some() { "#case" } else { "#default" }.into(),
        Escape { .. } => "#escape".into(),
        NoEscape => "#noescape".into(),
        OutputFormatBlock { .. } => "#outputformat".into(),
        AutoEsc => "#autoesc".into(),
        NoAutoEsc => "#noautoesc".into(),
        Setting { .. } => "#setting".into(),
        MixedContent => "#mixed_content".into(),
    }
}

fn assign_op(op: AssignOp) -> &'static str {
    match op {
        AssignOp::Equals => "=",
        AssignOp::PlusEquals => "+=",
        AssignOp::Arithmetic(ArithmeticOp::Subtraction) => "-=",
        AssignOp::Arithmetic(ArithmeticOp::Multiplication) => "*=",
        AssignOp::Arithmetic(ArithmeticOp::Division) => "/=",
        AssignOp::Arithmetic(ArithmeticOp::Modulo) => "%=",
        AssignOp::PlusPlus => "++",
        AssignOp::MinusMinus => "--",
    }
}

/// `Assignment.getOperatorTypeAsString()`.
pub fn assign_op_string(op: AssignOp) -> &'static str {
    assign_op(op)
}

/// `getDescription()` (`dump(false)`); `in_assignment_instruction` for an `Assignment` whose parent is an
/// `AssignmentInstruction`, `is_root` for the root `MixedContent`.
pub fn element_description_ctx(e: &Element, in_assignment_instruction: bool, is_root: bool) -> String {
    use ElementKind::*;
    let sym = element_symbol(e);
    match &e.kind {
        Text { text, .. } => format!("text {}", jquote(text)),
        Interpolation { .. } | NumericalInterpolation { .. } => e.dump_interpolation(false, false),
        Conditional { condition, .. } => match condition {
            Some(c) => format!("{sym} {}", c.canonical_form()),
            None => sym,
        },
        List { exp, loop_var, loop_var2, for_each, .. } => {
            let mut b = format!("{sym} ");
            if *for_each {
                b.push_str(&backslash_escape_identifier(loop_var.as_deref().unwrap_or("")));
                b.push_str(" in ");
                b.push_str(&exp.canonical_form());
            } else {
                b.push_str(&exp.canonical_form());
                if let Some(v) = loop_var {
                    b.push_str(" as ");
                    b.push_str(&backslash_escape_identifier(v));
                    if let Some(v2) = loop_var2 {
                        b.push_str(", ");
                        b.push_str(&backslash_escape_identifier(v2));
                    }
                }
            }
            b
        }
        Items { loop_var, loop_var2 } => {
            let mut b = format!("{sym} as {}", backslash_escape_identifier(loop_var));
            if let Some(v2) = loop_var2 {
                b.push_str(", ");
                b.push_str(&backslash_escape_identifier(v2));
            }
            b
        }
        UnifiedCall { name_exp, positional_args, named_args, body_params, .. } => {
            let mut sb = String::from("@");
            sb.push_str(&untearable(name_exp));
            if let Some(args) = positional_args {
                for (i, a) in args.iter().enumerate() {
                    if i != 0 {
                        sb.push(',');
                    }
                    sb.push(' ');
                    sb.push_str(&a.canonical_form());
                }
            } else if let Some(args) = named_args {
                for (k, v) in sorted_named_args(args) {
                    sb.push(' ');
                    sb.push_str(&backslash_escape_identifier(k));
                    sb.push('=');
                    sb.push_str(&untearable(v));
                }
            }
            if let Some(ps) = body_params {
                if !ps.is_empty() {
                    sb.push_str("; ");
                    sb.push_str(&ps.iter().map(|p| backslash_escape_identifier(p)).collect::<Vec<_>>().join(", "));
                }
            }
            sb
        }
        Nested(params) => {
            let mut sb = sym;
            for p in params.iter().flatten() {
                sb.push(' ');
                sb.push_str(&p.canonical_form());
            }
            sb
        }
        Import { name, namespace } => {
            format!("{sym} {} as {}", name.canonical_form(), target_identifier(namespace))
        }
        Include { name, encoding, parse, ignore_missing } => {
            let mut b = format!("{sym} {}", name.canonical_form());
            if let Some(x) = encoding {
                b.push_str(&format!(" encoding={}", x.canonical_form()));
            }
            if let Some(x) = parse {
                b.push_str(&format!(" parse={}", x.canonical_form()));
            }
            if let Some(x) = ignore_missing {
                b.push_str(&format!(" ignore_missing={}", x.canonical_form()));
            }
            b
        }
        Assignment { var_name, op, value, namespace, .. } => {
            let mut b = String::new();
            if !in_assignment_instruction {
                b.push_str(&sym);
                b.push(' ');
            }
            b.push_str(&target_identifier(var_name));
            if value.is_some() {
                b.push(' ');
            }
            b.push_str(assign_op(*op));
            if let Some(v) = value {
                b.push(' ');
                b.push_str(&v.canonical_form());
            }
            if !in_assignment_instruction {
                if let Some(ns) = namespace {
                    b.push_str(" in ");
                    b.push_str(&ns.canonical_form());
                }
            }
            b
        }
        AssignmentInstruction { namespace, .. } => {
            let mut b = format!("{sym}-container");
            if let Some(ns) = namespace {
                b.push_str(" in ");
                b.push_str(&ns.canonical_form());
            }
            b
        }
        BlockAssignment { var_name, namespace, .. } => {
            let mut b = format!("{sym} {var_name}");
            if let Some(ns) = namespace {
                b.push_str(" in ");
                b.push_str(&ns.canonical_form());
            }
            b.push_str(" = .nested_output");
            b
        }
        Macro { name, params, catch_all, function, .. } => {
            let mut sb = format!("{sym} {}", target_identifier(name));
            if *function {
                sb.push('(');
            }
            for (i, (p, d)) in params.iter().enumerate() {
                if *function {
                    if i != 0 {
                        sb.push_str(", ");
                    }
                } else {
                    sb.push(' ');
                }
                sb.push_str(&backslash_escape_identifier(p));
                if let Some(d) = d {
                    sb.push('=');
                    sb.push_str(&if *function { d.canonical_form() } else { untearable(d) });
                }
            }
            if let Some(c) = catch_all {
                if *function {
                    if !params.is_empty() {
                        sb.push_str(", ");
                    }
                } else {
                    sb.push(' ');
                }
                sb.push_str(c);
                sb.push_str("...");
            }
            if *function {
                sb.push(')');
            }
            sb
        }
        Switch { exp, .. } => format!("{sym} {}", exp.canonical_form()),
        Case { condition } => match condition {
            Some(c) => format!("{sym} {}", c.canonical_form()),
            None => sym,
        },
        Return(x) | Stop(x) => match x {
            Some(x) => format!("{sym} {}", x.canonical_form()),
            None => sym,
        },
        Escape { variable, exp, .. } => {
            format!("{sym} {} as {}", backslash_escape_identifier(variable), exp.canonical_form())
        }
        Setting { key, value } => format!("{sym} {key}={}", value.canonical_form()),
        Comment(text) => format!("comment {}", jquote(text)),
        MixedContent => {
            if is_root {
                "root".into()
            } else {
                sym
            }
        }
        Visit { node, namespaces } => {
            let mut b = format!("{sym} {}", node.canonical_form());
            if let Some(ns) = namespaces {
                b.push_str(" using ");
                b.push_str(&ns.canonical_form());
            }
            b
        }
        Recurse { node, namespaces } => {
            let mut b = sym;
            if let Some(n) = node {
                b.push(' ');
                b.push_str(&n.canonical_form());
            }
            if let Some(ns) = namespaces {
                b.push_str(" using ");
                b.push_str(&ns.canonical_form());
            }
            b
        }
        Transform { .. } => transform_description(e, None),
        _ => sym,
    }
}

/// `TransformBlock.dump`: the transform expression as `toString()` gives it (its source text when the template has
/// it, `exp_source`), the arguments in source order.
pub fn transform_description(e: &Element, exp_source: Option<String>) -> String {
    let sym = element_symbol(e);
    match &e.kind {
        ElementKind::Transform { exp, args, .. } => {
            let mut b = format!("{sym} {}", exp_source.unwrap_or_else(|| exp.canonical_form()));
            if let Some(args) = args {
                let mut sorted: Vec<&(String, Expr)> = args.iter().collect();
                sorted.sort_by_key(|(_, e)| (e.loc.begin_line, e.loc.begin_column));
                for (k, v) in sorted {
                    b.push_str(&format!(" {k}={}", untearable(v)));
                }
            }
            b
        }
        _ => sym,
    }
}

pub fn element_description(e: &Element) -> String {
    element_description_ctx(e, false, false)
}

/// The expressions among an element's parameters, with their `ParameterRole` names.
pub fn element_params(e: &Element) -> Vec<(&'static str, &Expr)> {
    use ElementKind::*;
    let mut v: Vec<(&'static str, &Expr)> = Vec::new();
    match &e.kind {
        Interpolation { exp, .. } => v.push(("content", exp)),
        NumericalInterpolation { exp, .. } => v.push(("content", exp)),
        Conditional { condition: Some(c), .. } => v.push(("condition", c)),
        List { exp, .. } => v.push(("list source", exp)),
        Assignment { value, namespace, .. } => {
            if let Some(x) = value {
                v.push(("assignment source", x));
            }
            if let Some(x) = namespace {
                v.push(("namespace", x));
            }
        }
        AssignmentInstruction { namespace: Some(x), .. } | BlockAssignment { namespace: Some(x), .. } => {
            v.push(("namespace", x))
        }
        UnifiedCall { name_exp, positional_args, named_args, .. } => {
            v.push(("callee", name_exp));
            for a in positional_args.iter().flatten() {
                v.push(("argument value", a));
            }
            if let Some(args) = named_args {
                for (_, x) in sorted_named_args(args) {
                    v.push(("argument value", x));
                }
            }
        }
        Transform { exp, args, .. } => {
            v.push(("callee", exp));
            if let Some(args) = args {
                for (_, x) in sorted_named_args(args) {
                    v.push(("argument value", x));
                }
            }
        }
        Nested(Some(ps)) => {
            for p in ps {
                v.push(("passed value", p));
            }
        }
        Import { name, .. } => v.push(("template name", name)),
        Include { name, encoding, parse, ignore_missing } => {
            v.push(("template name", name));
            if let Some(x) = parse {
                v.push(("\"parse\" parameter", x));
            }
            if let Some(x) = encoding {
                v.push(("\"encoding\" parameter", x));
            }
            if let Some(x) = ignore_missing {
                v.push(("\"ignore_missing\" parameter", x));
            }
        }
        Macro { params, .. } => {
            for (_, d) in params {
                if let Some(d) = d {
                    v.push(("parameter default", d));
                }
            }
        }
        Switch { exp, .. } => v.push(("value", exp)),
        Case { condition: Some(c) } => v.push(("condition", c)),
        Return(Some(x)) | Stop(Some(x)) => v.push(("value", x)),
        OutputFormatBlock { param } => v.push(("value", param)),
        Escape { exp, .. } => v.push(("expression template", exp)),
        Setting { value, .. } => v.push(("item value", value)),
        Visit { node, namespaces } => {
            v.push(("node", node));
            if let Some(x) = namespaces {
                v.push(("namespace", x));
            }
        }
        Recurse { node, namespaces } => {
            if let Some(x) = node {
                v.push(("node", x));
            }
            if let Some(x) = namespaces {
                v.push(("namespace", x));
            }
        }
        _ => {}
    }
    v
}

/// The expressions among an expression's parameters, with their roles.
pub fn expr_params(e: &Expr) -> Vec<(&'static str, &Expr)> {
    use ExprKind::*;
    let mut v: Vec<(&'static str, &Expr)> = Vec::new();
    match &e.kind {
        String { dynamic: Some(parts), .. } => {
            for p in parts {
                if let StringPart::Interpolation(el) = p {
                    if let crate::ast::ElementKind::Interpolation { exp, .. }
                    | crate::ast::ElementKind::NumericalInterpolation { exp, .. } = &el.kind
                    {
                        v.push(("value part", exp));
                    }
                }
            }
        }
        List(items) => {
            for i in items {
                v.push(("item value", i));
            }
        }
        Hash(entries) => {
            for (k, x) in entries {
                v.push(("item key", k));
                v.push(("item value", x));
            }
        }
        Parenthetical(x) => v.push(("enclosed operand", x)),
        Not(x) => v.push(("right-hand operand", x)),
        UnaryPlusMinus { exp, .. } => v.push(("right-hand operand", exp)),
        AddConcat(l, r) | And(l, r) | Or(l, r) => {
            v.push(("left-hand operand", l));
            v.push(("right-hand operand", r));
        }
        Arithmetic { lhs, rhs, .. } | Comparison { lhs, rhs, .. } => {
            v.push(("left-hand operand", lhs));
            v.push(("right-hand operand", rhs));
        }
        Range { lhs, rhs, .. } => {
            v.push(("left-hand operand", lhs));
            if let Some(r) = rhs {
                v.push(("right-hand operand", r));
            }
        }
        Dot { target, .. } => v.push(("left-hand operand", target)),
        DynamicKey { target, key } => {
            v.push(("left-hand operand", target));
            v.push(("enclosed operand", key));
        }
        MethodCall { target, args } => {
            v.push(("callee", target));
            for a in args {
                v.push(("argument value", a));
            }
        }
        BuiltIn(bi) => {
            v.push(("left-hand operand", &bi.target));
            if let Some(args) = &bi.args {
                for a in args {
                    v.push(("argument value", a));
                }
            }
        }
        DefaultTo { lhs, rhs } => {
            v.push(("left-hand operand", lhs));
            if let Some(r) = rhs {
                v.push(("right-hand operand", r));
            }
        }
        Exists(x) => v.push(("left-hand operand", x)),
        Lambda { body, .. } => v.push(("value", body)),
        _ => {}
    }
    v
}

/// `getNodeTypeSymbol()` of an expression.
pub fn expr_symbol(e: &Expr) -> String {
    use ExprKind::*;
    match &e.kind {
        Number(_) | String { .. } | Boolean(_) | Identifier(_) | BuiltinVariable { .. } => e.canonical_form(),
        List(_) => "[...]".into(),
        Hash(_) => "{...}".into(),
        Parenthetical(_) => "(...)".into(),
        Not(_) => "!".into(),
        UnaryPlusMinus { minus, .. } => if *minus { "-..." } else { "+..." }.into(),
        AddConcat(..) => "+".into(),
        Arithmetic { op, .. } => match op {
            ArithmeticOp::Subtraction => "-",
            ArithmeticOp::Multiplication => "*",
            ArithmeticOp::Division => "/",
            ArithmeticOp::Modulo => "%",
        }
        .into(),
        Comparison { op, .. } => op.clone(),
        Range { end, .. } => match end {
            RangeEnd::Exclusive => "..<",
            RangeEnd::SizeLimited => "..*",
            _ => "..",
        }
        .into(),
        And(..) => "&&".into(),
        Or(..) => "||".into(),
        Dot { .. } => ".".into(),
        DynamicKey { .. } => "...[...]".into(),
        MethodCall { .. } => "...(...)".into(),
        BuiltIn(bi) => {
            if matches!(
                bi.category,
                crate::builtins::Category::ParseTimeParameters | crate::builtins::Category::ParseTimeLambdaParameters
            ) {
                format!("?{}(...)", bi.key)
            } else {
                format!("?{}", bi.key)
            }
        }
        DefaultTo { .. } => "...!...".into(),
        Exists(_) => "??".into(),
        Lambda { .. } => "->".into(),
    }
}

/// The element or expression found to be the blamer.
pub enum Blamer<'a> {
    Element(&'a Element),
    Expr(&'a Expr),
}

pub fn node_type_symbol_of_blamer(b: &Blamer) -> String {
    match b {
        Blamer::Element(e) => element_symbol(e),
        Blamer::Expr(e) => expr_symbol(e),
    }
}

/// `_ErrorDescriptionBuilder.findBlaming`.
pub fn find_blaming<'a>(parent: &'a Element, blamed: &Expr) -> Option<(Blamer<'a>, &'static str)> {
    for (role, p) in element_params(parent) {
        if std::ptr::eq(p, blamed) {
            return Some((Blamer::Element(parent), role));
        }
        if let Some(b) = find_in_expr(p, blamed, 1) {
            return Some(b);
        }
    }
    None
}

fn find_in_expr<'a>(parent: &'a Expr, blamed: &Expr, depth: usize) -> Option<(Blamer<'a>, &'static str)> {
    if depth > 50 {
        return None;
    }
    for (role, p) in expr_params(parent) {
        if std::ptr::eq(p, blamed) {
            return Some((Blamer::Expr(parent), role));
        }
        if let Some(b) = find_in_expr(p, blamed, depth + 1) {
            return Some(b);
        }
    }
    None
}
