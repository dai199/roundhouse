// Not left to the params lowering as written: it reads an `expect` list of literal keys only, so a splatted
// constant (`params.expect(comment: [:commenter, *Comment::TEXT_FIELDS])`) left the whole call a raw Hash `expect`
// no emitted program answers. A constant a model or library class assigns a literal list of Symbols (`TEXT_FIELDS =
// %i[body].freeze`) is that list, so its keys are written in its place; any other splat stays, and so does the refusal.
use crate::app::App;
use crate::det::HashMap;
use crate::expr::{Expr, ExprNode, Literal};
use crate::ident::ClassId;

pub(super) fn apply(app: &mut App) {
    let owners: Vec<ClassId> =
        app.models.iter().map(|m| m.name.clone()).chain(app.library_classes.iter().map(|c| c.name.clone())).collect();
    let mut lists = HashMap::default();
    for owner in &owners {
        // Not one a namespaced class of the same name may shadow (`Admin::Comment` beside `Comment`): which one a
        // reference reaches depends on where it is written.
        let nested = format!("::{}", owner.0.as_str());
        if owners.iter().any(|other| other.0.as_str().ends_with(&nested)) {
            continue;
        }
        for (name, value) in super::class_macros::literal_constants(app, std::slice::from_ref(owner)) {
            // Symbols only: the readers take no String key either.
            if let ExprNode::Array { elements, .. } = &*value.node
                && elements.iter().all(|e| matches!(&*e.node, ExprNode::Lit { value: Literal::Sym { .. } }))
            {
                lists.insert(format!("{}::{}", owner.0.as_str(), name.as_str()), elements.clone());
            }
        }
    }
    if lists.is_empty() {
        return;
    }
    for controller in &mut app.controllers {
        for action in controller.actions_mut() {
            crate::lower::controller_to_library::util::map_expr_mut(&mut action.body, &|e| rewrite(e, &lists));
        }
    }
}

fn rewrite(e: &Expr, lists: &HashMap<String, Vec<Expr>>) -> Option<Expr> {
    let ExprNode::Send { recv: Some(recv), method, args, block: None, .. } = &*e.node else { return None };
    let bare_params = matches!(&*recv.node, ExprNode::Send { recv: None, method, args, block: None, .. }
        if method.as_str() == "params" && args.is_empty());
    if method.as_str() != "expect" || !bare_params || args.len() != 1 {
        return None;
    }
    let mut out = e.clone();
    let ExprNode::Send { args, .. } = &mut *out.node else { return None };
    let ExprNode::Hash { entries, .. } = &mut *args[0].node else { return None };
    let mut changed = false;
    for (_, value) in entries.iter_mut() {
        let ExprNode::Array { elements, .. } = &mut *value.node else { continue };
        let mut keys = Vec::with_capacity(elements.len());
        for element in elements.drain(..) {
            let list = match &*element.node {
                ExprNode::Splat { value } => match &*value.node {
                    ExprNode::Const { path } => {
                        lists.get(&path.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("::"))
                    }
                    _ => None,
                },
                _ => None,
            };
            match list {
                Some(list) => {
                    keys.extend(list.iter().map(|key| Expr::new(element.span, (*key.node).clone())));
                    changed = true;
                }
                None => keys.push(element),
            }
        }
        *elements = keys;
    }
    changed.then_some(out)
}
