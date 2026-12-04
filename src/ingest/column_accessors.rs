//! A model's own accessor for one of its columns (`def title=(t)`,
//! `def body`) is the one Rails calls, and its `super` is the accessor
//! ActiveRecord generates in a module the class includes: here a call to
//! that generated accessor, which the model lowering keeps as
//! `_write_title_raw(value)` / `_read_title_raw` (its coercion and
//! normalization included, and not through a `[]=` the model may
//! define). Written before the lowerings: a bare `super` in a writer
//! passes the parameter's value at that point, and `lower::param_rebind`
//! renames a reassigned parameter's later reads, this one among them.

use crate::App;
use crate::dialect::{MethodDef, MethodReceiver, ModelBodyItem};
use crate::expr::{Expr, ExprNode};
use crate::ident::{Symbol, VarId};

pub(super) fn rewrite_super(app: &mut App) {
    for model in &mut app.models {
        let Some(table) = app.schema.tables.get(&model.table.0) else { continue };
        let columns: Vec<String> = table.columns.iter().map(|c| c.name.as_str().to_string()).collect();
        for item in &mut model.body {
            let ModelBodyItem::Method { method, .. } = item else { continue };
            if method.receiver != MethodReceiver::Instance || method.name_span.is_synthetic() {
                continue;
            }
            let name = method.name.as_str();
            let (column, writer) = match name.strip_suffix('=') {
                Some(c) => (c, true),
                None => (name, false),
            };
            if !columns.iter().any(|c| c == column) || method.params.len() != usize::from(writer) {
                continue;
            }
            let target = if writer { format!("_write_{column}_raw") } else { format!("_read_{column}_raw") };
            super_as_call(method, &target);
        }
    }
}

/// Each `super` in the accessor `method` as a call to `target`: a writer's `super(x)` passes `x`, a reader's
/// `super()` nothing. A bare `super` passes the method's own parameters, so it is rewritten only when they are the
/// accessor's (one for a writer, none for a reader); otherwise it stays, as Rails' raises ArgumentError. Whether any
/// `super` was rewritten.
pub(super) fn super_as_call(method: &mut MethodDef, target: &str) -> bool {
    let writer = method.name.as_str().ends_with('=');
    let params: Vec<Symbol> = method.params.iter().map(|p| p.name.clone()).collect();
    let bare = (params.len() == usize::from(writer)).then_some(params.as_slice());
    rewrite(&mut method.body, target, writer, bare)
}

fn rewrite(e: &mut Expr, target: &str, writer: bool, bare: Option<&[Symbol]>) -> bool {
    let mut rewrote = false;
    e.node.for_each_child_mut(&mut |c| rewrote |= rewrite(c, target, writer, bare));
    let ExprNode::Super { args } = &*e.node else { return rewrote };
    let span = e.span;
    let args = match (args, bare) {
        (Some(args), _) if args.len() == usize::from(writer) => args.clone(),
        (None, Some(params)) => params.iter().map(|p| Expr::new(span, ExprNode::Var { id: VarId(0), name: p.clone() })).collect(),
        _ => return rewrote,
    };
    *e = Expr::new(span, ExprNode::Send { recv: None, method: Symbol::from(target), args, block: None, parenthesized: writer });
    true
}
