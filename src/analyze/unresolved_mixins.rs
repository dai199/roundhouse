//! Not the error a model's `include` of a missing module is: the emit leaves these mixins out, so the class still loads.

use crate::app::App;
use crate::dialect::{ControllerBodyItem, ModelBodyItem};
use crate::expr::{Expr, ExprNode};
use crate::diagnostic::Diagnostic;

// Not resolved by name: the runtime and the lowerings stand in for these without a module of that name.
const RAILS: &[&str] = &[
    "AbstractController", "ActionCable", "ActionController", "ActionDispatch", "ActionMailbox", "ActionMailer", "ActionText",
    "ActionView", "ActiveJob", "ActiveModel", "ActiveRecord", "ActiveStorage", "ActiveSupport", "GlobalID", "Rails", "Turbo",
];

pub(super) fn diagnose(app: &App) -> Vec<Diagnostic> {
    let mut found: Vec<(&str, &Expr, String)> = Vec::new();
    let look = |class: &'_ str, expr: &'_ Expr, includes: bool| -> Vec<String> {
        let ExprNode::Send { recv: None, method, args, block: None, .. } = &*expr.node else { return Vec::new() };
        if !(matches!(method.as_str(), "extend" | "prepend") || includes && method.as_str() == "include") {
            return Vec::new();
        }
        args.iter()
            .filter_map(|arg| match &*arg.node {
                ExprNode::Const { path } => Some(path.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
                _ => None,
            })
            .filter(|path| !known(app, class, path))
            .map(|path| path.join("::"))
            .collect()
    };
    for controller in &app.controllers {
        for item in &controller.body {
            if let ControllerBodyItem::Unknown { expr, .. } = item {
                found.extend(look(controller.name.0.as_str(), expr, true).into_iter().map(|m| (controller.name.0.as_str(), expr, m)));
            }
        }
    }
    for model in &app.models {
        for item in &model.body {
            if let ModelBodyItem::Unknown { expr, .. } = item {
                found.extend(look(model.name.0.as_str(), expr, false).into_iter().map(|m| (model.name.0.as_str(), expr, m)));
            }
        }
    }
    for class in &app.library_classes {
        for expr in &class.unknown_calls {
            found.extend(look(class.name.0.as_str(), expr, false).into_iter().map(|m| (class.name.0.as_str(), expr, m)));
        }
    }
    found
        .into_iter()
        .map(|(class, expr, module)| {
            let ExprNode::Send { method, .. } = &*expr.node else { unreachable!() };
            crate::lower::residue_diagnostic(
                "unresolved_mixin",
                method.as_str(),
                expr.span,
                "no such module",
                format!("`{method} {module}` in `{class}`: neither the app nor the runtime has that module, so its methods are missing from `{class}`"),
            )
        })
        .collect()
}

fn known(app: &App, class: &str, path: &[&str]) -> bool {
    let rooted = matches!(path.first(), Some(&"" | &"Object"));
    let path = &path[usize::from(rooted)..];
    let Some(root) = path.first() else { return true };
    let name = path.join("::");
    if RAILS.contains(root) || *root == "T" || crate::gems::is_stdlib_namespace(root) || crate::gems::is_core_constant(path)
        || crate::gems::is_runtime_class(&name) || crate::gems::ported_runtime_constants().contains(&name)
        || app.gem_lock.as_ref().is_some_and(|lock| {
            crate::gems::lock_gems_owning_constant(lock, &name).iter().any(|gem| crate::gems::fate_of(gem) != crate::gems::GemFate::Unknown)
        })
    {
        return true;
    }
    let mut names = vec![name.clone()];
    let mut scope = Some(class).filter(|_| !rooted);
    while let Some(at) = scope {
        names.push(format!("{at}::{name}"));
        scope = at.rsplit_once("::").map(|(outer, _)| outer);
    }
    // Not only an exact name: a directory's namespace is a module no file writes.
    app.library_classes.iter().map(|c| c.name.0.as_str()).chain(app.models.iter().map(|m| m.name.0.as_str())).chain(app.controllers.iter().map(|c| c.name.0.as_str()))
        .any(|c| names.iter().any(|n| c.strip_prefix(n.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))))
}
