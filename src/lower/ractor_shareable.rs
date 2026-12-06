//! `Ractor.make_shareable(value)` and `define_method(name,
//! &Ractor.shareable_proc { … })` on a target other than CRuby and JRuby.
//!
//! CRuby and JRuby keep both calls as written, so the program stays as
//! shareable across Ractors as its source. No other target has `Ractor`
//! (Spinel's is unchecked): there the first is `value.freeze` and the
//! second `define_method(name) { … }`, which define the same method. This
//! runs before the analysis, on the app that target lowers, and sets
//! `App::ractor_lowered`, so a call it misses is reported
//! (docs/data/ruby-and-erb.md).

use crate::app::App;
use crate::expr::{Expr, ExprNode};
use crate::ident::Symbol;

pub fn lower(app: &mut App) {
    super::for_each_hook_body(app, &mut rewrite);
    super::for_each_emit_body(app, &mut rewrite);
    super::for_each_test_body(app, &mut rewrite);
}

fn rewrite(e: &mut Expr) {
    e.node.for_each_child_mut(&mut rewrite);
    if let Some(value) = crate::expr::ractor_make_shareable_value(e) {
        let value = value.clone();
        *e.node = ExprNode::Send { recv: Some(value), method: Symbol::from("freeze"), args: Vec::new(), block: None, parenthesized: false };
        return;
    }
    if let ExprNode::Send { method, block: Some(block), .. } = &mut *e.node
        && method.as_str() == "define_method"
        && let Some(lambda) = crate::expr::ractor_shareable_proc_block(block)
    {
        *block = lambda.clone();
    }
}
