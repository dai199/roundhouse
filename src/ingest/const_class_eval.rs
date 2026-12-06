//! A library body's `Const.class_eval { def … }` and `Const.instance_eval {
//! def … }` (#2519): regexp_parser defines `terminal?` on its expression
//! classes this way, from the body of `module Regexp::Expression`:
//!
//! ```ruby
//! module Gadget
//!   Shared.class_eval { def terminal?; self.class.terminal? end }
//!   Group.instance_eval { def terminal?; false end }
//! end
//! ```
//!
//! Ruby runs the block with `self` the receiver, so a `def` in a
//! `class_eval` (`module_eval`, `class_exec`, `module_exec`) block is an
//! instance method of it and a `def self.m` a class method; in an
//! `instance_eval` block both are singleton methods of it. Ingest kept the
//! statement only as a class-body call of the enclosing class, which no
//! tree replays, so the methods never existed.
//!
//! Each such statement whose block takes no parameters and holds nothing
//! but `def`s on its `self`, on a receiver Rubydex resolves (lexically, from
//! where the statement is written) to a class or module the program
//! declares, becomes one more opening of that class holding the methods,
//! placed where the statement runs among the class's openings in its file,
//! so a later definition stands over an earlier one. Anything else stays a
//! class-body call and is reported as dropped, as before:
//! - a block with any other statement, a `def Other.m`, or parameters;
//! - a block that touches a class variable: Ruby looks it up from the
//!   block's lexical scope, where an opening would find the class's;
//! - a block whose methods read a bare constant that the opening, written
//!   in the receiver's own namespace, would find elsewhere than Ruby does
//!   from the block's scope (#2206 keeps initializer blocks the same way);
//! - a receiver that is not a class or module of the program.

use crate::App;
use crate::analyze::ConstResolver;
use crate::dialect::{LibraryClass, MethodDef, MethodReceiver};
use crate::expr::{Expr, ExprNode};
use crate::ident::{ClassId, Symbol};
use crate::span::{SourceFile, Span};

/// The methods one statement defines, and on which class.
struct Lifted {
    target: ClassId,
    methods: Vec<MethodDef>,
    statement: Span,
}

pub(super) fn lift(app: &mut App, sources: &[SourceFile], resolver: &ConstResolver) {
    let declared: crate::det::HashSet<String> = app
        .library_classes
        .iter()
        .flat_map(|c| {
            std::iter::once(c.name.0.as_str().to_string())
                .chain(c.constants.iter().map(move |(n, _)| format!("{}::{}", c.name.0.as_str(), n.as_str())))
        })
        .chain(app.models.iter().map(|m| m.name.0.as_str().to_string()))
        .chain(resolver.defined_names().into_iter().map(str::to_string))
        .collect();
    let mut lifted: Vec<Lifted> = Vec::new();
    for lc in &app.library_classes {
        for call in &lc.unknown_calls {
            if let Some(found) = lifted_call(app, sources, resolver, &declared, call) {
                lifted.push(found);
            }
        }
    }
    if lifted.is_empty() {
        return;
    }
    let taken: crate::det::HashSet<Span> = lifted.iter().map(|l| l.statement).collect();
    for lc in &mut app.library_classes {
        lc.unknown_calls.retain(|call| !taken.contains(&call.span));
    }
    for Lifted { target, methods, statement } in lifted {
        let is_module = app.library_classes.iter().find(|c| c.name == target).is_some_and(|c| c.is_module);
        let opening = LibraryClass {
            name: target.clone(),
            is_module,
            parent: None,
            parent_span: Span::synthetic(),
            includes: Vec::new(),
            include_spans: Vec::new(),
            include_statements: Vec::new(),
            methods,
            nullable_columns: Vec::new(),
            origin: None,
            constants: Vec::new(),
            conditional_definitions: Vec::new(),
            unknown_calls: Vec::new(),
            class_ivar_initializers: Vec::new(),
        };
        // Before the first opening of the class its file writes after the
        // statement, else after the class's last opening: the emit keeps a
        // name's openings in this order within a file.
        let same_file_after = |c: &LibraryClass| {
            c.name == target && c.source_span().is_some_and(|s| s.file == statement.file && s.start > statement.end)
        };
        let at = match app.library_classes.iter().position(same_file_after) {
            Some(at) => at,
            None => app.library_classes.iter().rposition(|c| c.name == target).map_or(app.library_classes.len(), |at| at + 1),
        };
        app.library_classes.insert(at, opening);
    }
}

fn lifted_call(
    app: &App,
    sources: &[SourceFile],
    resolver: &ConstResolver,
    declared: &crate::det::HashSet<String>,
    call: &Expr,
) -> Option<Lifted> {
    let ExprNode::Send { recv: Some(recv), method, args, block: Some(block), .. } = &*call.node else { return None };
    let singleton = match method.as_str() {
        "class_eval" | "module_eval" | "class_exec" | "module_exec" => false,
        "instance_eval" => true,
        _ => return None,
    };
    if !args.is_empty() {
        return None;
    }
    let ExprNode::Const { path } = &*recv.node else { return None };
    let ExprNode::Lambda { params, rest_param: None, extra_params, block_param: None, body, .. } = &*block.node else {
        return None;
    };
    if !params.is_empty() || !extra_params.is_empty() {
        return None;
    }
    let target = resolver.namespace(recv.span, path)?.clone();
    if !app.library_classes.iter().any(|c| c.name == target) {
        return None;
    }
    let text = source_text(sources, call.span)?;
    let statement = text.get(call.span.start as usize..call.span.end as usize)?;
    if statement.contains("@@") {
        return None;
    }
    let statements: Vec<&Expr> = match &*body.node {
        ExprNode::Seq { exprs } => exprs.iter().collect(),
        _ => vec![body],
    };
    let mut methods = Vec::new();
    for statement in statements {
        let mut def = statement.nested_def()?.clone();
        if def.receiver == MethodReceiver::Class && !on_self(text, def.name_span) {
            return None;
        }
        if singleton {
            def.receiver = MethodReceiver::Class;
        }
        def.enclosing_class = Some(target.0.clone());
        methods.push(def);
    }
    if methods.is_empty() || !methods.iter().all(|m| constants_agree(app, resolver, declared, &target, m)) {
        return None;
    }
    Some(Lifted { target, methods, statement: call.span })
}

fn source_text(sources: &[SourceFile], span: Span) -> Option<&str> {
    sources.get((span.file.0 as usize).checked_sub(1)?).map(|f| f.text.as_str())
}

/// Whether the `def` whose name starts at `name` is written `def self.m`
/// (not `def Other.m`, which defines on `Other`).
fn on_self(text: &str, name: Span) -> bool {
    text.get(..name.start as usize).is_some_and(|head| head.trim_end().trim_end_matches('.').trim_end().ends_with("self"))
}

/// Whether every constant `method` reads names the same thing from the
/// opening as from where the block is written. The opening sits in
/// `target`'s own namespace: a bare name is looked up in `target` and each
/// enclosing namespace, then in `target`'s ancestors.
fn constants_agree(
    app: &App,
    resolver: &ConstResolver,
    declared: &crate::det::HashSet<String>,
    target: &ClassId,
    method: &MethodDef,
) -> bool {
    let mut reads: Vec<(Span, Vec<Symbol>)> = Vec::new();
    collect_constants(&method.body, &mut reads);
    for param in &method.params {
        if let Some(default) = &param.default {
            collect_constants(default, &mut reads);
        }
    }
    reads.into_iter().all(|(span, path)| {
        if path.first().is_some_and(|s| s.as_str().is_empty()) || resolver.rooted(span, &path) {
            return true;
        }
        let written = path.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("::");
        let from_block = resolver.resolved_name(span, &path).map(str::to_string);
        let from_opening = from_opening(app, declared, target, &written);
        match (&from_block, &from_opening) {
            (Some(block), Some(opening)) => block == opening,
            // Neither finds it in a namespace of the program: the top level's, or nobody's.
            (None, None) => true,
            (Some(block), None) => *block == written,
            (None, Some(_)) => false,
        }
    })
}

/// What `written`, read in an opening of `target`, names among the
/// program's declarations: `target`'s own and each enclosing namespace's,
/// then each ancestor's. None when only the top level could hold it.
fn from_opening(app: &App, declared: &crate::det::HashSet<String>, target: &ClassId, written: &str) -> Option<String> {
    let mut scope = Some(target.0.as_str());
    while let Some(prefix) = scope {
        let candidate = format!("{prefix}::{written}");
        if declared.contains(&candidate) {
            return Some(candidate);
        }
        scope = prefix.rsplit_once("::").map(|(p, _)| p);
    }
    let mut pending = vec![target.clone()];
    let mut seen: crate::det::HashSet<ClassId> = crate::det::HashSet::default();
    while let Some(current) = pending.pop() {
        if !seen.insert(current.clone()) {
            continue;
        }
        let candidate = format!("{}::{written}", current.0.as_str());
        if current != *target && declared.contains(&candidate) {
            return Some(candidate);
        }
        for c in app.library_classes.iter().filter(|c| c.name == current) {
            pending.extend(c.parent.iter().cloned());
            pending.extend(c.includes.iter().cloned());
        }
    }
    None
}

fn collect_constants(expr: &Expr, out: &mut Vec<(Span, Vec<Symbol>)>) {
    if let ExprNode::Const { path } = &*expr.node {
        out.push((expr.span, path.clone()));
    }
    expr.node.for_each_child(&mut |child| collect_constants(child, out));
}
