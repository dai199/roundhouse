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
use crate::dialect::{MethodReceiver, ModelBodyItem};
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
            if !columns.iter().any(|c| c == column) || (writer && method.params.len() != 1) || (!writer && !method.params.is_empty()) {
                continue;
            }
            let target = if writer { format!("_write_{column}_raw") } else { format!("_read_{column}_raw") };
            let param = method.params.first().map(|p| p.name.clone());
            super_as_call(&mut method.body, &target, writer, param.as_ref());
        }
    }
}

/// Each `super` in an accessor's body `e` as a call to `method`: a writer's `super(x)` passes `x` and its bare
/// `super` its parameter, a reader's `super` passes nothing. Whether any `super` was rewritten.
pub(super) fn super_as_call(e: &mut Expr, method: &str, writer: bool, param: Option<&Symbol>) -> bool {
    let mut rewrote = false;
    e.node.for_each_child_mut(&mut |c| rewrote |= super_as_call(c, method, writer, param));
    let ExprNode::Super { args } = &*e.node else { return rewrote };
    let span = e.span;
    let args = if writer {
        match args {
            Some(args) if args.len() == 1 => args.clone(),
            None => match param {
                Some(p) => vec![Expr::new(span, ExprNode::Var { id: VarId(0), name: p.clone() })],
                None => return rewrote,
            },
            _ => return rewrote,
        }
    } else {
        if args.as_ref().is_some_and(|a| !a.is_empty()) {
            return rewrote;
        }
        Vec::new()
    };
    *e = Expr::new(span, ExprNode::Send { recv: None, method: Symbol::from(method), args, block: None, parenthesized: writer });
    true
}
