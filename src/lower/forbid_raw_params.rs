//! `Post.new(params[:post])` → `Post.new(ActiveRecord::Base._no_raw_params?(p = params[:post]) ? {} : p)`: a request's params
//! reach the emitted program as a plain Hash, which no longer says whether a `permit` answered it. Rails refuses the
//! unpermitted ones with `ActiveModel::ForbiddenAttributesError`, so the call that hands them over does.

use crate::app::App;
use crate::det::HashSet;
use crate::expr::{Expr, ExprNode, LValue, Literal};
use crate::ident::{ClassId, Symbol};
use crate::ty::Ty;

/// Each takes the attributes of one record.
const WRITES: &[&str] = &["new", "build", "create", "create!", "update", "update!", "assign_attributes", "attributes="];

/// Each takes conditions, which may be a String or nil as well.
const CONDITIONS: &[&str] = &[
    "where", "find_by", "find_by!", "find_or_create_by", "find_or_create_by!", "find_or_initialize_by", "create_or_find_by", "create_or_find_by!",
];

pub fn apply_forbid_raw_params(app: &mut App) {
    // Not in an app that turns the check off by hand: the config's own setting is read at run time.
    let mut permits_all = false;
    super::for_each_hook_body_ref(app, &mut |body| permits_all |= sets_permit_all(body));
    if permits_all {
        return;
    }
    // Not a model with an `initialize` of its own: what its `new` takes is the app's to say.
    let models: HashSet<ClassId> = app.models.iter()
        .filter(|m| app.schema.tables.contains_key(&m.table.0) && !m.methods().any(|d| d.name.as_str() == "initialize"))
        .map(|m| m.name.clone())
        .collect();
    let none = HashSet::default();
    for controller in &mut app.controllers {
        let helpers: HashSet<Symbol> = controller.actions()
            .filter(|a| a.params.fields.is_empty() && is_raw(tail(&a.body), &none, &none))
            .map(|a| a.name.clone())
            .collect();
        for action in controller.actions_mut() {
            let locals = raw_locals(&action.body, &helpers);
            rewrite(&mut action.body, &models, &helpers, &locals);
        }
    }
}

fn sets_permit_all(e: &Expr) -> bool {
    let mut found = matches!(&*e.node, ExprNode::Send { method, .. } if method.as_str() == "permit_all_parameters=")
        || matches!(&*e.node, ExprNode::Assign { target: LValue::Attr { name, .. }, .. } if name.as_str().trim_end_matches('=') == "permit_all_parameters");
    e.node.for_each_child(&mut |c| found |= sets_permit_all(c));
    found
}

fn tail(e: &Expr) -> &Expr {
    match &*e.node {
        ExprNode::Seq { exprs } if !exprs.is_empty() => tail(exprs.last().unwrap()),
        _ => e,
    }
}

/// The request's params, or a part of them, that no `permit` answered.
fn is_raw(e: &Expr, helpers: &HashSet<Symbol>, locals: &HashSet<Symbol>) -> bool {
    match &*e.node {
        ExprNode::Var { name, .. } => locals.contains(name),
        ExprNode::Ivar { name } => name.as_str() == "params",
        ExprNode::Send { recv: None, method, args, block: None, .. } if args.is_empty() => {
            method.as_str() == "params" || helpers.contains(method)
        }
        // `params[:post] || {}`: Rails refuses the first, and an empty Hash has nothing to refuse.
        ExprNode::BoolOp { op: crate::expr::BoolOpKind::Or, left, right, .. } => {
            let empty = matches!(&*right.node, ExprNode::Hash { entries, .. } if entries.is_empty());
            is_raw(left, helpers, locals) && (empty || is_raw(right, helpers, locals))
        }
        // Not with a default of the app's own: Rails hands a String or a Hash of its own back as it is.
        ExprNode::Send { recv: Some(r), method, args, block: None, .. } if method.as_str() == "fetch" => {
            let empty = |d: &Expr| matches!(&*d.node, ExprNode::Hash { entries, .. } if entries.is_empty());
            args.iter().skip(1).all(empty) && is_raw(r, helpers, locals)
        }
        ExprNode::Send { recv: Some(r), method, block: None, .. } => {
            matches!(method.as_str(), "[]" | "require" | "dig" | "except" | "slice" | "without" | "merge" | "reverse_merge" | "with_defaults" | "compact" | "compact_blank" | "deep_dup")
                && is_raw(r, helpers, locals)
        }
        _ => false,
    }
}

/// The locals each of whose assignments is raw: one also assigned a permitted Hash may hold that.
fn raw_locals(body: &Expr, helpers: &HashSet<Symbol>) -> HashSet<Symbol> {
    fn visit(e: &Expr, helpers: &HashSet<Symbol>, raw: &mut HashSet<Symbol>, other: &mut HashSet<Symbol>) {
        let assigned = |target: &LValue| match target {
            LValue::Var { name, .. } => Some(name.clone()),
            _ => None,
        };
        match &*e.node {
            ExprNode::Assign { target, value } => {
                if let Some(name) = assigned(target) {
                    if is_raw(value, helpers, raw) { raw.insert(name) } else { other.insert(name) };
                }
            }
            ExprNode::OpAssign { target, .. } => other.extend(assigned(target)),
            ExprNode::MultiAssign { targets, .. } => other.extend(targets.iter().filter_map(assigned)),
            // Not the outer local of the same name.
            ExprNode::Lambda { params, .. } => other.extend(params.iter().cloned()),
            // `permit!` marks the object itself, which the local still names.
            ExprNode::Send { recv: Some(r), method, .. } if method.as_str() == "permit!" => {
                if let ExprNode::Var { name, .. } = &*r.node {
                    other.insert(name.clone());
                }
            }
            _ => {}
        }
        e.node.for_each_child(&mut |c| visit(c, helpers, raw, other));
    }
    let (mut raw, mut other) = (HashSet::default(), HashSet::default());
    visit(body, helpers, &mut raw, &mut other);
    raw.retain(|name| !other.contains(name));
    raw
}

fn rewrite(e: &mut Expr, models: &HashSet<ClassId>, helpers: &HashSet<Symbol>, locals: &HashSet<Symbol>) {
    e.node.for_each_child_mut(&mut |c| rewrite(c, models, helpers, locals));
    let empty_for_nil = match &*e.node {
        ExprNode::Send { recv: Some(r), method, args, .. } if matches!(args.as_slice(), [arg] if is_raw(arg, helpers, locals)) => {
            let name = method.as_str();
            // Not on a receiver of no known class: a Hash has an `update` too. Only a record answers `assign_attributes`.
            let record = takes_attributes(r, models) || (r.ty.as_ref().is_none_or(|t| matches!(t, Ty::Untyped | Ty::Var { .. })) && matches!(name, "assign_attributes" | "attributes="));
            match name {
                _ if !record => return,
                // Not nil's: Rails builds an empty record from it, and refuses it in an `update`.
                "new" | "build" | "create" | "create!" => true,
                _ if WRITES.contains(&name) || CONDITIONS.contains(&name) => false,
                _ => return,
            }
        }
        _ => return,
    };
    let ExprNode::Send { args, .. } = &mut *e.node else { return };
    let arg = args.remove(0);
    let span = arg.span;
    let ty = arg.ty.clone();
    let typed = |node: ExprNode, ty: Option<Ty>| {
        let mut e = Expr::new(span, node);
        e.ty = ty;
        e
    };
    let name = Symbol::from(format!("__raw_params{}", span.end));
    let bound = typed(ExprNode::Assign { target: LValue::Var { id: crate::ident::VarId(0), name: name.clone() }, value: arg }, ty.clone());
    let base = Expr::new(span, ExprNode::Const { path: vec![Symbol::from("ActiveRecord"), Symbol::from("Base")] });
    let refused = ExprNode::Send { recv: Some(base), method: Symbol::from("_no_raw_params?"), args: vec![bound], block: None, parenthesized: true };
    let absent = if empty_for_nil {
        typed(ExprNode::Hash { entries: Vec::new(), kwargs: false }, None)
    } else {
        typed(ExprNode::Lit { value: Literal::Nil }, Some(Ty::Nil))
    };
    // Not a call that answers the value it checked: Spinel would hold every Hash it is handed as one type.
    args.push(typed(
        ExprNode::If {
            cond: typed(refused, Some(Ty::Bool)),
            then_branch: absent,
            else_branch: typed(ExprNode::Var { id: crate::ident::VarId(0), name }, ty),
        },
        Some(Ty::Untyped),
    ));
}

/// A model, a record, a Relation or an association of one.
fn takes_attributes(e: &Expr, models: &HashSet<ClassId>) -> bool {
    if let ExprNode::Const { path } = &*e.node {
        let name = path.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("::");
        return models.contains(&ClassId(Symbol::from(name.as_str())));
    }
    fn of(ty: &Ty, models: &HashSet<ClassId>) -> bool {
        match ty.peel_nilable() {
            Ty::Class { id, .. } => models.contains(id),
            Ty::Relation { of } => models.contains(of),
            Ty::Array { elem } => of(elem, models),
            _ => false,
        }
    }
    e.ty.as_ref().is_some_and(|ty| of(ty, models))
}
