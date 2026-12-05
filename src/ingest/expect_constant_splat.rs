// Not left to the params lowering as written: it reads an `expect` list of literal keys only, so a splatted
// constant (`params.expect(comment: [:commenter, *Comment::TEXT_FIELDS])`) left the whole call a raw Hash `expect`
// no emitted program answers. A constant a model or library class assigns a literal list of Symbols (`TEXT_FIELDS =
// %i[body].freeze`) is that list, so its keys are written in its place; any other splat stays, and so does the refusal.
use crate::app::App;
use crate::expr::{Expr, ExprNode, Literal};
use crate::ident::{ClassId, Symbol};

pub(super) fn apply(app: &mut App) {
    // Out of the app while they are rewritten, so a splat's constant is read only where one is met: most apps have none.
    let mut controllers = std::mem::take(&mut app.controllers);
    for controller in &mut controllers {
        for action in controller.actions_mut() {
            crate::lower::controller_to_library::util::map_expr_mut(&mut action.body, &|e| rewrite(e, app));
        }
    }
    app.controllers = controllers;
}

fn rewrite(e: &Expr, app: &App) -> Option<Expr> {
    let ExprNode::Send { recv: Some(recv), method, args, block: None, .. } = &*e.node else { return None };
    if method.as_str() != "expect" || !crate::lower::controller_to_library::rewrites::is_bare_params(recv) || args.len() != 1 {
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
            let list = if let ExprNode::Splat { value } = &*element.node
                && let ExprNode::Const { path } = &*value.node
            {
                symbol_list(app, &path.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("::"))
            } else {
                None
            };
            match list {
                Some(list) => {
                    keys.extend(list.into_iter().map(|key| Expr::new(element.span, *key.node)));
                    changed = true;
                }
                None => keys.push(element),
            }
        }
        *elements = keys;
    }
    changed.then_some(out)
}

/// The keys `Owner::NAME` is: a literal list of Symbols the model or library class `Owner` assigns.
fn symbol_list(app: &App, path: &str) -> Option<Vec<Expr>> {
    let (owner, name) = path.rsplit_once("::")?;
    // Not one a namespaced class of the same name may shadow (`Admin::Comment` beside `Comment`): which one a
    // reference reaches depends on where it is written.
    let nested = format!("::{owner}");
    if app.models.iter().map(|m| &m.name).chain(app.library_classes.iter().map(|c| &c.name)).any(|other| other.0.as_str().ends_with(&nested)) {
        return None;
    }
    let value = super::class_macros::literal_constants(app, &[ClassId(Symbol::from(owner))]).remove(&Symbol::from(name))?;
    // Symbols only: the readers take no String key either.
    let ExprNode::Array { elements, .. } = *value.node else { return None };
    elements.iter().all(|e| matches!(&*e.node, ExprNode::Lit { value: Literal::Sym { .. } })).then_some(elements)
}
