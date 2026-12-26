//! A `Kernel#binding` on the Spinel target.
//!
//! Spinel compiles ahead of time and keeps no local environment to hand
//! out: it refuses the whole program for a `binding` in code it compiles,
//! a lambda nothing calls included (rack's `BUILDER_TOPLEVEL_BINDING`). The
//! one form it answers is `binding.local_variable_get(:name)`. So each
//! other call is reported, and one that runs after the program has loaded
//! becomes a `raise`, as a gem's `require` of a library the tree lacks does
//! (`ingest::absence_guards`): the tree builds, and only the code that
//! would have used the binding fails. The Ruby family keeps the call.

use crate::App;
use crate::diagnostic::{Diagnostic, Severity};
use crate::expr::{Expr, ExprNode, Literal};
use crate::ident::Symbol;
use crate::span::Span;

/// `app` with each `binding` Spinel cannot answer reported and, where it
/// runs after load, raising; `None` when it has none.
pub(crate) fn without_binding(app: &App, target: &str) -> Option<App> {
    let mut found = false;
    super::for_each_emit_body_ref(app, &mut |body| found |= mentions(body));
    // An app method of the name anywhere keeps its calls, as a `require` of the app's own does.
    if !found || defines_binding(app) {
        return None;
    }
    let mut out = app.clone();
    let mut load_time = super::defined_const_fold::load_time_roots(&out);
    load_time.extend(out.boot_program.iter().map(|e| e as *const Expr as usize));
    super::for_each_emit_body(&mut out, &mut |body| {
        let loading = load_time.contains(&(body as *const Expr as usize));
        rewrite(body, loading, &|span| place(app, span), target);
    });
    Some(out)
}

fn defines_binding(app: &App) -> bool {
    let named = |name: &Symbol| name.as_str() == "binding";
    app.models.iter().any(|m| m.methods().any(|d| named(&d.name)))
        || app.library_classes.iter().chain(&app.rails_application).any(|c| c.methods.iter().any(|d| named(&d.name)))
        || app.controllers.iter().any(|c| {
            c.actions().any(|a| named(&a.name))
                || c.body.iter().any(|i| matches!(i, crate::dialect::ControllerBodyItem::ClassMethod { method, .. } if named(&method.name)))
        })
        || app.test_modules.iter().any(|t| {
            t.helpers.iter().any(|d| named(&d.name)) || t.inner_classes.iter().any(|c| c.methods.iter().any(|d| named(&d.name)))
        })
}

fn is_binding(e: &Expr) -> bool {
    let ExprNode::Send { recv, method, args, block: None, .. } = &*e.node else { return false };
    method.as_str() == "binding"
        && args.is_empty()
        && recv.as_ref().is_none_or(|r| {
            matches!(&*r.node, ExprNode::Const { path }
                if path.iter().map(Symbol::as_str).filter(|s| !s.is_empty()).eq(["Kernel"]))
        })
}

/// `binding.local_variable_get(:name)`, which Spinel reads as the local.
fn reads_a_named_local(e: &Expr) -> bool {
    matches!(&*e.node, ExprNode::Send { recv: Some(recv), method, args, block: None, .. }
        if method.as_str() == "local_variable_get"
            && matches!(&*recv.node, ExprNode::Send { recv: None, .. })
            && is_binding(recv)
            && matches!(args.as_slice(), [name]
                if matches!(&*name.node, ExprNode::Lit { value: Literal::Sym { .. } | Literal::Str { .. } })))
}

fn mentions(e: &Expr) -> bool {
    if reads_a_named_local(e) {
        return false;
    }
    let mut found = is_binding(e);
    e.node.for_each_child(&mut |c| found = found || mentions(c));
    found
}

/// `loading`: the expression runs while the program loads, where a `raise` would stop every run of a tree that built.
fn rewrite(e: &mut Expr, loading: bool, place: &dyn Fn(Span) -> String, target: &str) {
    if reads_a_named_local(e) {
        return;
    }
    if is_binding(e) {
        let mut reported = Diagnostic::unsupported(
            e.span,
            Some(Symbol::from(target)),
            "binding",
            if loading {
                "an ahead-of-time build keeps no local environment to answer it, and it runs as the program loads"
            } else {
                "an ahead-of-time build keeps no local environment to answer it; the call raises NotImplementedError"
            },
        );
        // Not an error where the call raises: a gem's `binding` the app never runs would refuse an app that works.
        if !loading {
            reported.severity = Severity::Warning;
        }
        crate::emit::diagnostics::push(reported);
        if !loading {
            *e.node = raising(e.span, format!("`binding` is not supported on Spinel ({})", place(e.span)));
        }
        return;
    }
    if let ExprNode::Send { recv, method, args, block, .. } = &mut *e.node {
        let deferred = recv.is_none() && matches!(method.as_str(), "lambda" | "proc" | "define_method");
        for part in recv.iter_mut().chain(args.iter_mut()) {
            rewrite(part, loading, place, target);
        }
        if let Some(block) = block {
            match &mut *block.node {
                // The block of any other call may run at once (`instance_eval { … }`).
                ExprNode::Lambda { .. } if !deferred => {
                    block.node.for_each_child_mut(&mut |c| rewrite(c, loading, place, target));
                }
                _ => rewrite(block, loading, place, target),
            }
        }
        return;
    }
    let loading = loading && !matches!(&*e.node, ExprNode::Lambda { .. });
    e.node.for_each_child_mut(&mut |c| rewrite(c, loading, place, target));
}

fn raising(span: Span, message: String) -> ExprNode {
    let mut class = Expr::new(span, ExprNode::Const { path: vec![Symbol::from("NotImplementedError")] });
    class.decisions |= crate::expr::GENERATED_CONST_REF;
    let text = Expr::new(span, ExprNode::Lit { value: Literal::Str { value: message } });
    ExprNode::Raise {
        value: Expr::new(
            span,
            ExprNode::Send { recv: Some(class), method: Symbol::from("new"), args: vec![text], block: None, parenthesized: true },
        ),
    }
}

/// `gizmo-0.1.0/lib/gizmo/builder.rb:1`: not the source's whole path, which names the machine that built the tree.
fn place(app: &App, span: Span) -> String {
    let Some(source) = (span.file.0 as usize).checked_sub(1).and_then(|i| app.sources.get(i)) else {
        return "generated code".to_string();
    };
    let path = source.path.as_str();
    let short = ["/.roundhouse/source_gems/", "/app/", "/lib/", "/config/", "/test/"]
        .iter()
        .find_map(|root| path.find(root).map(|at| if root.contains("source_gems") { &path[at + root.len()..] } else { &path[at + 1..] }))
        .unwrap_or(path);
    format!("{short}:{}", source.line_col(span.start).0)
}
