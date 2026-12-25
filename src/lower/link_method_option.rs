//! `link_to "Delete", post, method: :delete` as Rails' `convert_options_to_data_attributes` has it: `data-method="delete"`
//! and `rel="nofollow"`, `remote: true` as `data-remote="true"`. As a plain attribute, `method="delete"` told the browser
//! nothing, and the link was a GET.

use crate::app::App;
use crate::expr::{Expr, ExprNode, InterpPart, Literal};
use crate::ident::Symbol;
use crate::ty::Ty;

pub fn apply_link_method_option_lowering(app: &mut App) {
    // An app's own `link_to` takes its own options.
    let own: Vec<Symbol> = ["link_to", "link_to_if", "link_to_unless", "link_to_unless_current"]
        .into_iter()
        .map(Symbol::from)
        .filter(|name| app.helper_method_index.contains_key(name))
        .collect();
    for view in &mut app.views {
        rewrite(&mut view.body, &own);
    }
    for class in &mut app.library_classes {
        for method in &mut class.methods {
            rewrite(&mut method.body, &own);
        }
    }
}

fn rewrite(e: &mut Expr, own: &[Symbol]) {
    e.node.for_each_child_mut(&mut |child| rewrite(child, own));
    let ExprNode::Send { recv: None, method, args, block, .. } = &mut *e.node else { return };
    // The condition of a `link_to_if` and the name, which a block stands in for, come before the url.
    let before_url = match method.as_str() {
        "link_to" | "link_to_unless_current" => 1,
        "link_to_if" | "link_to_unless" => 2,
        _ => return,
    } - usize::from(block.is_some() && method.as_str() == "link_to");
    if own.contains(method) || args.len() <= before_url + 1 {
        return;
    }
    if let Some(Expr { node, .. }) = args.last_mut()
        && let ExprNode::Hash { entries, .. } = &mut **node
    {
        convert(entries);
    }
}

fn convert(entries: &mut Vec<(Expr, Expr)>) {
    let literal = |e: &Expr| match &*e.node {
        ExprNode::Lit { value: Literal::Sym { value } } => Some(value.as_str().to_string()),
        ExprNode::Lit { value: Literal::Str { value } } => Some(value.clone()),
        _ => None,
    };
    // Under a String key too, as Rails stringifies them.
    let named = |entry: &(Expr, Expr), name: &str| literal(&entry.0).is_some_and(|key| key == name);
    let str_lit = |like: &Expr, text: &str| {
        let mut e = Expr::new(like.span, ExprNode::Lit { value: Literal::Str { value: text.to_string() } });
        e.ty = Some(Ty::Str);
        e
    };
    let key = |like: &Expr, name: &str| {
        let mut e = Expr::new(like.span, ExprNode::Lit { value: Literal::Sym { value: Symbol::from(name) } });
        e.ty = Some(Ty::Sym);
        e
    };
    if let Some(at) = entries.iter().position(|entry| named(entry, "remote")) {
        let (name, value) = entries.remove(at);
        let on = str_lit(&value, "true");
        let shown = match &*value.node {
            ExprNode::Lit { value: Literal::Nil | Literal::Bool { value: false } } => None,
            ExprNode::Lit { .. } => Some(on),
            _ => {
                let nil = Expr::new(value.span, ExprNode::Lit { value: Literal::Nil });
                Some(Expr::new(value.span, ExprNode::If { cond: value.clone(), then_branch: on, else_branch: nil }))
            }
        };
        if let Some(shown) = shown {
            entries.push((key(&name, "data-remote"), shown));
        }
    }
    let Some(at) = entries.iter().position(|entry| named(entry, "method")) else { return };
    let (name, value) = entries.remove(at);
    if matches!(&*value.node, ExprNode::Lit { value: Literal::Nil }) {
        return;
    }
    if !literal(&value).is_some_and(|verb| verb.eq_ignore_ascii_case("get")) {
        match entries.iter_mut().find(|entry| named(entry, "rel")) {
            None => entries.push((key(&name, "rel"), str_lit(&value, "nofollow"))),
            Some((_, rel)) if matches!(&*rel.node, ExprNode::Lit { value: Literal::Nil }) => *rel = str_lit(rel, "nofollow"),
            Some((_, rel)) => match literal(rel) {
                Some(text) if text.contains("nofollow") => {}
                Some(text) => *rel = str_lit(rel, format!("{text} nofollow").trim_start()),
                None => {
                    let parts = vec![InterpPart::Expr { expr: rel.clone() }, InterpPart::Text { value: " nofollow".to_string() }];
                    *rel = Expr::new(rel.span, ExprNode::StringInterp { parts });
                    rel.ty = Some(Ty::Str);
                }
            },
        }
    }
    let shown = literal(&value).map(|verb| str_lit(&value, &verb)).unwrap_or(value);
    entries.push((key(&name, "data-method"), shown));
}
