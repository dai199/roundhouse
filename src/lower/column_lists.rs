//! `pluck([:title, :qty])`: Rails flattens a column call's Array argument into its arguments (`pluck`, `pick`,
//! `select`, `group`, `order`, `reorder`), and the runtime's methods take the names one by one, so the Array's elements
//! become the call's arguments. Only on a call proved to be the model's query: a receiverless call or `self` in a
//! model's body, a constant naming a model, a relation, or an untyped chain link rooted on one; and not where the
//! model writes a method of that name, which Ruby calls with the Array as written (a class method on its constant, a
//! class or instance method on its implicit receiver, whose side the body doesn't say).

use super::alias_attribute_keys::LISTS;
use crate::app::App;
use crate::det::HashSet;
use crate::expr::{Expr, ExprNode};
use crate::ident::ClassId;
use crate::ty::Ty;

/// Chain links that answer a relation of their receiver's model, through which an untyped link is rooted.
const RELATIONS: &[&str] = &["where", "not", "rewhere", "order", "reorder", "select", "group", "all", "limit", "offset", "distinct"];

struct Models {
    models: HashSet<ClassId>,
    /// The listed methods a model writes (or inherits from one that does), and whether each is an instance method.
    own: HashSet<(ClassId, &'static str, bool)>,
}

pub fn apply_column_lists(app: &mut App) {
    let subclasses = super::sti_bases(app).into_keys().chain(super::plain_subclass_bases(app).into_keys());
    let models: HashSet<ClassId> = app.models.iter().map(|m| m.name.clone()).chain(subclasses).collect();
    let methods = crate::analyze::SourceMethodIndex::new(app);
    let mut own = HashSet::default();
    for class in &models {
        for &name in LISTS {
            if methods.class_method(class, name) {
                own.insert((class.clone(), name, false));
            }
            if methods.instance_method(class, name) {
                own.insert((class.clone(), name, true));
            }
        }
    }
    let cx = Models { models, own };
    super::for_each_owned_hook_body(app, &mut |owner, body| flatten(body, owner, &cx));
    super::for_each_view_and_test_body(app, &mut |body| flatten(body, None, &cx));
}

fn flatten(expr: &mut Expr, owner: Option<&ClassId>, cx: &Models) {
    expr.node.for_each_child_mut(&mut |c| flatten(c, owner, cx));
    let ExprNode::Send { recv, method, args, .. } = &mut *expr.node else { return };
    if LISTS.contains(&method.as_str())
        && args.iter().any(|a| matches!(&*a.node, ExprNode::Array { .. }))
        && on_model(recv.as_ref(), owner, method.as_str(), cx)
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
fn on_model(recv: Option<&Expr>, owner: Option<&ClassId>, method: &str, cx: &Models) -> bool {
    let own = |class: &ClassId, instance: bool| cx.own.contains(&(class.clone(), method, instance));
    match recv.map(|recv| (&*recv.node, recv.ty.as_ref())) {
        None | Some((ExprNode::SelfRef, _)) => {
            owner.is_some_and(|class| cx.models.contains(class) && !own(class, false) && !own(class, true))
        }
        Some((ExprNode::Const { path }, _)) => {
            let class = crate::analyze::mixin_path_id(path);
            cx.models.contains(&class) && !own(&class, false)
        }
        Some((_, Some(Ty::Relation { .. }))) => true,
        Some((ExprNode::Send { recv: inner, method: link, .. }, None | Some(Ty::Untyped | Ty::Var { .. })))
            if RELATIONS.contains(&link.as_str()) =>
        {
            on_model(inner.as_ref(), owner, link.as_str(), cx)
        }
        _ => false,
    }
}
