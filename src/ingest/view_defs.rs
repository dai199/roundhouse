//! `def more?` at the top of a template, called further down. Rails compiles a template to a method, so the `def` defines
//! one on the view's class as the template runs. A view here is a function, and the method is a lambda of its own instead:
//! `rh_more_p = -> { @count >= 8 }`, called as `rh_more_p.call`. It reads and writes the template's instance variables, as
//! the method does.
//!
//! What a lambda would answer otherwise keeps the `nested def` report:
//! - a `def` in a block or a branch, one that takes a block or yields, and a name defined twice;
//! - a call that comes before the `def`, or from the body of an earlier one: Ruby finds the method by then only at run time;
//! - a call in the body of the name of one of the template's locals, which a lambda reads and a method does not;
//! - one that may answer markup and may answer text: a value's mark of safety does not outlive a call on Spinel, so which
//!   of the two it is has to be known here. One that answers only markup is called inside `raw`.

use crate::App;
use crate::det::{HashMap, HashSet};
use crate::dialect::{MethodDef, MethodReceiver};
use crate::expr::{BlockStyle, Expr, ExprNode, LValue, Literal};
use crate::ident::{Symbol, VarId};

pub(super) fn lower(app: &mut App) {
    if !app.views.iter().any(|view| holds_def(&view.body)) {
        return;
    }
    let helpers: HashSet<Symbol> = app
        .library_classes
        .iter()
        .filter(|c| c.is_module && c.name.0.as_str().ends_with("Helper"))
        .flat_map(|c| c.methods.iter().map(|m| m.name.clone()))
        .collect();
    for view in &mut app.views {
        if !holds_def(&view.body) {
            continue;
        }
        let mut locals = HashSet::default();
        assigned(&view.body, &mut locals);
        locals.extend(view.strict_locals.iter().flatten().map(|p| p.name.clone()));
        let mut lowered = view.body.clone();
        if let Some(names) = defs_as_lambdas(&mut lowered, &locals, &helpers)
            && calls_follow(&view.body, &names)
        {
            rewrite_calls(&mut lowered, &names);
            view.body = lowered;
        }
    }
}

fn holds_def(e: &Expr) -> bool {
    let mut found = e.nested_def().is_some();
    e.node.for_each_child(&mut |c| found = found || holds_def(c));
    found
}

fn assigned(e: &Expr, out: &mut HashSet<Symbol>) {
    match &*e.node {
        ExprNode::Assign { target, .. } | ExprNode::OpAssign { target, .. } => local(target, out),
        ExprNode::MultiAssign { targets, .. } => targets.iter().for_each(|t| local(t, out)),
        ExprNode::Lambda { params, rest_param, extra_params, block_param, .. } => {
            out.extend(params.iter().chain(rest_param).chain(block_param).cloned());
            out.extend(extra_params.iter().map(|p| p.name.clone()));
        }
        _ => {}
    }
    e.node.for_each_child(&mut |c| assigned(c, out));
}

fn local(target: &LValue, out: &mut HashSet<Symbol>) {
    if let LValue::Var { name, .. } = target {
        out.insert(name.clone());
    }
}

/// The lambda a `def` became, and whether it answers markup.
struct Made {
    name: Symbol,
    markup: bool,
}

enum Answer {
    Markup,
    Text,
    Either,
}

/// What a helper of Rails' answers: markup it marks safe, or text.
fn rails_answer(helper: &str) -> Answer {
    match helper {
        // Safe only as they are asked, or by what they are given.
        "render" | "capture" | "truncate" | "excerpt" | "t" | "translate" | "content_for" | "cycle" => Answer::Either,
        "raw" | "tag" | "button_to" | "safe_join" | "simple_format" | "sanitize" | "highlight" | "h" | "html_escape" | "link_to_unless"
        | "link_to_unless_current" | "options_for_select" | "options_from_collection_for_select" | "grouped_options_for_select"
        | "csrf_meta_tags" => Answer::Markup,
        _ if crate::lower::html_safe::SAFE_BUFFER_HELPERS.contains(&helper)
            || ["_tag", "_field", "_area", "_select", "_button", "_box"].iter().any(|end| helper.ends_with(end)) =>
        {
            Answer::Markup
        }
        _ => Answer::Text,
    }
}

/// Whether the method answers only markup, or none of it; `None` where neither is known. `made`: the `def`s before it.
fn answers_markup(method: &MethodDef, made: &HashMap<Symbol, Made>, helpers: &HashSet<Symbol>) -> Option<bool> {
    fn answers<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
        match &*e.node {
            ExprNode::Seq { exprs } => exprs.last().into_iter().for_each(|last| answers(last, out)),
            ExprNode::If { then_branch, else_branch, .. } => {
                answers(then_branch, out);
                answers(else_branch, out);
            }
            ExprNode::Case { arms, .. } => arms.iter().for_each(|arm| answers(&arm.body, out)),
            ExprNode::BoolOp { left, right, .. } => {
                answers(left, out);
                answers(right, out);
            }
            // Collected below, wherever it stands.
            ExprNode::Return { .. } => {}
            _ => out.push(e),
        }
    }
    fn returned<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
        if let ExprNode::Return { value } = &*e.node {
            answers(value, out);
        }
        // `for_each_child` lends each child no longer than the call, so the ones a `return` may stand in are named.
        match &*e.node {
            ExprNode::Seq { exprs } => exprs.iter().for_each(|e| returned(e, out)),
            ExprNode::If { then_branch, else_branch, .. } => {
                returned(then_branch, out);
                returned(else_branch, out);
            }
            ExprNode::Case { arms, .. } => arms.iter().for_each(|arm| returned(&arm.body, out)),
            ExprNode::Send { block: Some(block), .. } => returned(block, out),
            ExprNode::Lambda { body, .. } => returned(body, out),
            _ => {}
        }
    }
    let mut values = Vec::new();
    answers(&method.body, &mut values);
    returned(&method.body, &mut values);
    let mut markup = None;
    for value in values {
        let safe = match &*value.node {
            // An empty text or nil is written alike either way.
            ExprNode::Lit { value: Literal::Nil } => continue,
            ExprNode::Lit { value: Literal::Str { value } } if value.is_empty() => continue,
            ExprNode::Send { recv: None, method, .. } => match made.get(method) {
                Some(made) => made.markup,
                None if helpers.contains(method) => return None,
                None => match rails_answer(method.as_str()) {
                    Answer::Markup => true,
                    Answer::Text => false,
                    Answer::Either => return None,
                },
            },
            ExprNode::Send { recv: Some(recv), method, args, .. } => {
                method.as_str() == "html_safe" && args.is_empty()
                    || matches!(&*recv.node, ExprNode::Send { recv: None, method, args, .. } if method.as_str() == "tag" && args.is_empty())
            }
            _ => false,
        };
        if *markup.get_or_insert(safe) != safe {
            return None;
        }
    }
    Some(markup.unwrap_or(false))
}

/// The template's statements with each `def` as its lambda, and what they are called; `None` where one cannot be.
fn defs_as_lambdas(body: &mut Expr, locals: &HashSet<Symbol>, helpers: &HashSet<Symbol>) -> Option<HashMap<Symbol, Made>> {
    fn statements(e: &mut Expr, f: &mut dyn FnMut(&mut Expr) -> bool) -> bool {
        match &mut *e.node {
            ExprNode::Seq { exprs } => exprs.iter_mut().all(|e| statements(e, f)),
            _ => f(e),
        }
    }
    let mut names: HashMap<Symbol, Made> = HashMap::default();
    let ok = statements(body, &mut |statement| {
        let Some(method) = statement.nested_def().cloned() else { return !holds_def(statement) };
        let name = lambda_name(&method.name);
        if locals.contains(&name) || names.contains_key(&method.name) || !stands_alone(&method, locals) {
            return false;
        }
        let Some(markup) = answers_markup(&method, &names, helpers) else { return false };
        names.insert(method.name.clone(), Made { name: name.clone(), markup });
        let span = statement.span;
        *statement = Expr::new(span, ExprNode::Assign { target: LValue::Var { id: VarId(0), name }, value: lambda(method, span) });
        true
    });
    ok.then_some(names)
}

fn lambda_name(method: &Symbol) -> Symbol {
    let name = method.as_str();
    Symbol::from(match name.strip_suffix('?') {
        Some(asked) => format!("rh_{asked}_p"),
        None => match name.strip_suffix('!') {
            Some(bang) => format!("rh_{bang}_bang"),
            None => format!("rh_{name}"),
        },
    })
}

fn stands_alone(method: &MethodDef, locals: &HashSet<Symbol>) -> bool {
    fn takes_or_reads(e: &Expr, locals: &HashSet<Symbol>) -> bool {
        let here = match &*e.node {
            ExprNode::Yield { .. } | ExprNode::Super { .. } => true,
            ExprNode::Send { recv: None, method, args, .. } => {
                method.as_str() == "block_given?" || method.as_str() == "__method__" || args.is_empty() && locals.contains(method)
            }
            _ => e.nested_def().is_some(),
        };
        let mut found = here;
        e.node.for_each_child(&mut |c| found = found || takes_or_reads(c, locals));
        found
    }
    // A required parameter past an optional one or a rest is filled from the other end.
    let mut open = false;
    let ordered = method.params.iter().filter(|p| !p.keyword).all(|p| {
        let required = p.default.is_none() && !p.rest;
        open |= !required;
        !(required && open)
    });
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    ordered
        && method.receiver == MethodReceiver::Instance
        && method.name.as_str().trim_end_matches(['?', '!']).chars().all(word)
        && method.block_param.is_none()
        && !method.has_anonymous_block
        && method.unsupported_formals.is_none()
        && !takes_or_reads(&method.body, locals)
        && !method.params.iter().filter_map(|p| p.default.as_ref()).any(|d| takes_or_reads(d, locals))
}

fn lambda(method: MethodDef, span: crate::span::Span) -> Expr {
    let mut own = HashSet::default();
    assigned(&method.body, &mut own);
    let mut params = Vec::new();
    let mut extra_params = Vec::new();
    let mut rest_param = None;
    for param in method.params {
        if param.rest && !param.keyword {
            rest_param = Some(param.name);
        } else if param.keyword || param.default.is_some() || !extra_params.is_empty() {
            extra_params.push(param);
        } else {
            params.push(param.name);
        }
    }
    let taken: HashSet<Symbol> = params.iter().chain(&rest_param).cloned().chain(extra_params.iter().map(|p| p.name.clone())).collect();
    // The method's own: an assignment in the lambda would otherwise reach a local of the template's.
    let mut block_locals: Vec<Symbol> = own.into_iter().filter(|name| !taken.contains(name)).collect();
    block_locals.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    Expr::new(span, ExprNode::Lambda { params, rest_param, extra_params, block_param: None, block_locals, body: method.body, block_style: BlockStyle::Brace })
}

/// Whether every call of `names` comes after its `def`, a call from a `def` counted where that one stands, and takes no
/// block.
fn calls_follow(body: &Expr, names: &HashMap<Symbol, Made>) -> bool {
    fn walk(e: &Expr, names: &HashMap<Symbol, Made>, defined: &mut HashSet<Symbol>) -> bool {
        if let Some(method) = e.nested_def() {
            defined.insert(method.name.clone());
            return walk(&method.body, names, defined);
        }
        if let ExprNode::Send { recv, method, block, .. } = &*e.node
            && recv.as_ref().is_none_or(|r| matches!(&*r.node, ExprNode::SelfRef))
            && names.contains_key(method)
            && (block.is_some() || !defined.contains(method))
        {
            return false;
        }
        let mut ok = true;
        e.node.for_each_child(&mut |c| ok = ok && walk(c, names, defined));
        ok
    }
    walk(body, names, &mut HashSet::default())
}

fn rewrite_calls(e: &mut Expr, names: &HashMap<Symbol, Made>) {
    e.node.for_each_child_mut(&mut |c| rewrite_calls(c, names));
    if let ExprNode::Send { recv, method, parenthesized, .. } = &mut *e.node
        && recv.as_ref().is_none_or(|r| matches!(&*r.node, ExprNode::SelfRef))
        && let Some(made) = names.get(method)
    {
        *recv = Some(Expr::new(e.span, ExprNode::Var { id: VarId(0), name: made.name.clone() }));
        *method = Symbol::from("call");
        *parenthesized = true;
        if made.markup {
            let call = e.clone();
            *e.node = ExprNode::Send { recv: None, method: Symbol::from("raw"), args: vec![call], block: None, parenthesized: true };
        }
    }
}
