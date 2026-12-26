//! Not each target's own formatter: one keeps the fraction, another writes `+00:00` or takes no optional, where `ActiveSupport.format_db_time` is the same UTC text on all.

use crate::App;
use crate::build_target::BuildTarget;
use crate::diagnostic::Diagnostic;
use crate::expr::{Expr, ExprNode, InterpPart, Literal};
use crate::ident::{ClassId, Symbol, VarId};
use crate::ty::Ty;

// Not Kotlin, Swift, C# or Elixir, which have not been run on this.
pub(crate) fn writes_as_rails(target: BuildTarget) -> bool {
    matches!(
        target,
        BuildTarget::Rust | BuildTarget::Typescript | BuildTarget::TypescriptWorker | BuildTarget::Go | BuildTarget::Python | BuildTarget::Crystal
    )
}

pub fn lower_for_target(app: &App, target: BuildTarget) -> Option<(App, Vec<Diagnostic>)> {
    if !writes_as_rails(target) {
        return None;
    }
    let mut found = Vec::new();
    crate::lower::for_each_emit_body_ref(app, &mut |body| collect(body, &mut found));
    if found.is_empty() {
        return None;
    }
    if crate::emit::ruby::app_presents_time_zoned(app) {
        let mut unreachable = Vec::new();
        for view in app.views.iter().filter(|v| app.unreachable_views.contains(&v.name)) {
            collect(&view.body, &mut unreachable);
        }
        let refused = found.into_iter().map(|span| {
            let mut d = Diagnostic::unsupported(
                span,
                Some(Symbol::from(target.as_str())),
                "iso8601",
                "`config.time_zone` is not UTC, and Rails writes that zone's offset, which this target does not know",
            );
            if unreachable.contains(&span) {
                d.severity = crate::diagnostic::Severity::Warning;
            }
            d
        });
        return Some((app.clone(), refused.collect()));
    }
    let mut app = app.clone();
    // Not from 0: a name the app itself uses would shadow the receiver in the binding's own value.
    let mut next = 0usize;
    crate::lower::for_each_emit_body_ref(&app, &mut |body| next = next.max(after_own(body)));
    crate::lower::for_each_emit_body(&mut app, &mut |body| rewrite(body, &mut next));
    Some((app, Vec::new()))
}

fn record_time(e: &Expr) -> Option<&Expr> {
    let ExprNode::Send { recv: Some(recv), method, args, block: None, .. } = &*e.node else { return None };
    (method.as_str() == "to_rfc3339"
        && args.is_empty()
        && e.decisions & crate::expr::GROUNDED_TIME_FORMAT != 0
        && !crate::lower::time_calendar::is_stdlib_time_clock(recv)
        // Nor a local that is always a Time: it may hold the clock's, whose offset Ruby writes.
        && !matches!((&*recv.node, &recv.ty), (ExprNode::Var { .. }, Some(Ty::Time))))
    .then_some(recv)
}

fn collect(e: &Expr, out: &mut Vec<crate::span::Span>) {
    if record_time(e).is_some() {
        out.push(e.span);
    }
    e.node.for_each_child(&mut |c| collect(c, out));
}

fn after_own(e: &Expr) -> usize {
    let mut next = match &*e.node {
        ExprNode::Var { name, .. } => name.as_str().strip_prefix("rh_iso8601_").and_then(|n| n.parse::<usize>().ok()).map_or(0, |n| n.saturating_add(1)),
        _ => 0,
    };
    e.node.for_each_child(&mut |c| next = next.max(after_own(c)));
    next
}

fn rewrite(e: &mut Expr, next: &mut usize) {
    e.node.for_each_child_mut(&mut |c| rewrite(c, next));
    let Some(time) = record_time(e).cloned() else { return };
    let span = e.span;
    let typed = |node: ExprNode, ty: Ty| Expr { ty: Some(ty), ..Expr::new(span, node) };
    let send = |recv: Expr, method: &str, args: Vec<Expr>, ty: Ty| {
        typed(ExprNode::Send { recv: Some(recv), method: Symbol::from(method), parenthesized: !args.is_empty(), args, block: None }, ty)
    };
    let class = |name: &str| typed(ExprNode::Const { path: vec![Symbol::from(name)] }, Ty::Class { id: ClassId(Symbol::from(name)), args: vec![].into() });
    let int = |value: i64| typed(ExprNode::Lit { value: Literal::Int { value } }, Ty::Int);
    let text = |value: &str| InterpPart::Text { value: value.to_string() };

    let name = Symbol::from(format!("rh_iso8601_{next}"));
    *next += 1;
    let read = |ty: Ty| typed(ExprNode::Var { id: VarId(0), name: name.clone() }, ty);
    let cut = |at: i64, length: i64| InterpPart::Expr { expr: send(read(Ty::Str), "[]", vec![int(at), int(length)], Ty::Str) };
    let written = typed(ExprNode::StringInterp { parts: vec![cut(0, 10), text("T"), cut(11, 8), text("Z")] }, Ty::Str);
    let quoted = |value: &str| typed(ExprNode::Lit { value: Literal::Str { value: value.to_string() } }, Ty::Str);
    let raise = typed(
        ExprNode::Send {
            recv: None,
            method: Symbol::from("raise"),
            args: vec![class("NoMethodError"), quoted("undefined method 'iso8601' for nil")],
            block: None,
            parenthesized: true,
        },
        Ty::Nil,
    );
    let checked = typed(ExprNode::If { cond: send(read(Ty::Str), "empty?", Vec::new(), Ty::Bool), then_branch: raise, else_branch: written }, Ty::Str);
    // Not read off the receiver's type: a NOT NULL column's reader still answers an optional on Rust and Crystal.
    let stored = send(class("ActiveSupport"), "format_db_time", vec![time], Ty::Union { variants: vec![Ty::Str, Ty::Nil].into() });
    let value = typed(
        ExprNode::BoolOp { op: crate::expr::BoolOpKind::Or, surface: crate::expr::BoolOpSurface::Symbol, left: stored, right: quoted("") },
        Ty::Str,
    );
    *e = typed(ExprNode::Let { id: VarId(0), name: name.clone(), value, body: checked }, Ty::Str);
}
