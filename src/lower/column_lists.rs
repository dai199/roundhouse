//! `pluck([:title, :qty])`: Rails flattens a column call's Array argument into its arguments (`pluck`, `pick`,
//! `select`, `group`, `order`, `reorder`), and the runtime's methods take the names one by one, so the Array's elements
//! become the call's arguments. Only on a call proved to be the model's query: a receiverless call or `self` in a
//! model's body or in an association's scope (its target's), a constant naming a model, a relation, or an untyped
//! chain link rooted on one; and not where the model writes a method of that name, which Ruby calls with the Array as
//! written (a class method on its constant, and on `self` or its implicit receiver the method of the side of the body
//! it is written in, either outside a model's method).

use super::alias_attribute_keys::{LISTS, RELATIONS, self_sides};
use crate::app::App;
use crate::det::HashSet;
use crate::dialect::MethodReceiver;
use crate::expr::{Expr, ExprNode};
use crate::ident::ClassId;
use crate::ty::Ty;

struct Models {
    models: HashSet<ClassId>,
    /// The listed methods a model writes (or inherits from one that does), and whether each is an instance method.
    own: HashSet<(ClassId, &'static str, bool)>,
}

pub fn apply_column_lists(app: &mut App) {
    let subclasses = super::sti_bases(app).into_keys().chain(super::plain_subclass_bases(app).into_keys());
    let models: HashSet<ClassId> = app.models.iter().map(|m| m.name.clone()).chain(subclasses).collect();
    let own = super::alias_attribute_keys::own_methods(app, &models, LISTS);
    let cx = Models { models, own };
    super::for_each_sided_hook_body(app, &mut |owner, side, body| flatten(body, owner, side, &cx));
    super::for_each_view_and_test_body(app, &mut |body| flatten(body, None, None, &cx));
    super::for_each_association_scope(app, &mut |target, scope| flatten(scope, Some(target), None, &cx));
}

fn flatten(expr: &mut Expr, owner: Option<&ClassId>, side: Option<MethodReceiver>, cx: &Models) {
    expr.node.for_each_child_mut(&mut |c| flatten(c, owner, side, cx));
    let ExprNode::Send { recv, method, args, .. } = &mut *expr.node else { return };
    if LISTS.contains(&method.as_str())
        && args.iter().any(|a| matches!(&*a.node, ExprNode::Array { .. }))
        && on_model(recv.as_ref(), owner, side, method.as_str(), cx)
    {
        flatten_array_args(args);
    }
}

/// `f([a, b], c)` → `f(a, b, c)`: each Array argument's elements in its place.
pub(super) fn flatten_array_args(args: &mut Vec<Expr>) {
    let mut flat = Vec::with_capacity(args.len());
    for arg in std::mem::take(args) {
        match *arg.node {
            ExprNode::Array { elements, .. } => flat.extend(elements),
            _ => flat.push(arg),
        }
    }
    *args = flat;
}

/// Whether `method` on `recv` is the model's query method.
fn on_model(recv: Option<&Expr>, owner: Option<&ClassId>, side: Option<MethodReceiver>, method: &str, cx: &Models) -> bool {
    let own = |class: &ClassId, instance: bool| cx.own.contains(&(class.clone(), method, instance));
    match recv.map(|recv| (&*recv.node, recv.ty.as_ref())) {
        None | Some((ExprNode::SelfRef, _)) => owner
            .is_some_and(|class| cx.models.contains(class) && !self_sides(side).iter().any(|&instance| own(class, instance))),
        Some((ExprNode::Const { path }, _)) => {
            let class = crate::analyze::mixin_path_id(path);
            cx.models.contains(&class) && !own(&class, false)
        }
        Some((_, Some(Ty::Relation { .. }))) => true,
        Some((ExprNode::Send { recv: inner, method: link, .. }, None | Some(Ty::Untyped | Ty::Var { .. })))
            if RELATIONS.contains(&link.as_str()) =>
        {
            on_model(inner.as_ref(), owner, side, link.as_str(), cx)
        }
        _ => false,
    }
}
