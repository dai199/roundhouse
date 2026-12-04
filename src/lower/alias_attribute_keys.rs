//! `where(name: …)`, `order(:name)`, `pluck(:name)`, `self[:name]` with
//! `alias_attribute :name, :title`: the column the alias stands for.
//!
//! Rails 8.1 resolves an alias wherever an attribute is named
//! (`attribute_aliases`): in a condition hash, an order, a pluck or a
//! calculation, and in `read_attribute`/`[]`/`update_column`. Here those
//! names become SQL and storage slots, so the alias is renamed to its
//! column before any other lowering reads the key, on the model the call
//! is made on:
//!
//! - a receiverless call or `self`, in one of a model's own bodies, or in
//!   an association's scope (its target's);
//! - a constant naming a model;
//! - a receiver typed as a model, a relation of one, or an array of one;
//! - the receiver of a chain link whose own type isn't known
//!   (`where.not(name: …)`), by the chain's root.
//!
//! A Symbol or a String names the attribute alike, as a Hash key or as an
//! argument, except a String in `order`/`reorder`, which is SQL text there.
//! A listed call that names a declared alias on a receiver whose type isn't
//! known is reported ([`unresolved`], in `check`): the column would be one
//! the table doesn't have. So is an alias keyed under a table in a nested
//! condition (`where(widgets: { name: … })`), which isn't renamed. A
//! receiver known to be something else (a Hash's `[:name]`, `params[:name]`,
//! a view's own `select`) is left alone.

use crate::app::App;
use crate::det::{HashMap, HashSet};
use crate::dialect::{Association, ModelBodyItem};
use crate::diagnostic::Diagnostic;
use crate::expr::{Expr, ExprNode, Literal};
use crate::ident::{ClassId, Symbol};
use crate::span::Span;
use crate::ty::Ty;

/// Calls whose Hash arguments' keys name attributes.
const CONDITIONS: &[&str] = &[
    "where", "not", "rewhere", "find_by", "find_by!", "find_sole_by", "exists?", "destroy_by", "delete_by",
    "find_or_create_by", "find_or_create_by!", "find_or_initialize_by", "create_or_find_by", "create_or_find_by!",
    "update_columns",
];
/// Calls whose Symbol arguments name attributes, and whose Hash arguments' keys do (`order(name: :desc)`).
const COLUMNS: &[&str] = &[
    "order", "reorder", "pluck", "pick", "select", "group", "minimum", "maximum", "sum", "average", "count",
];
/// Calls on a record whose first argument names an attribute.
const ATTRIBUTE: &[&str] = &[
    "read_attribute", "write_attribute", "[]", "[]=", "update_column", "attribute_present?", "has_attribute?",
];

/// Each model's aliases, its ancestors' included (an STI subclass reads its parent's).
struct Aliases(HashMap<ClassId, HashMap<Symbol, Symbol>>);

impl Aliases {
    fn of(app: &App) -> Self {
        let own: HashMap<ClassId, Vec<(Symbol, Symbol)>> = app
            .models
            .iter()
            .map(|m| (m.name.clone(), crate::ingest::alias_attribute::aliases(m, &app.schema)))
            .collect();
        let parents: HashMap<&ClassId, Option<&ClassId>> = app.models.iter().map(|m| (&m.name, m.parent.as_ref())).collect();
        let mut out = HashMap::default();
        for model in &app.models {
            let mut map = HashMap::default();
            let mut at = Some(&model.name);
            let mut seen = HashSet::default();
            while let Some(class) = at.filter(|c| seen.insert((*c).clone())) {
                for (new, old) in own.get(class).into_iter().flatten() {
                    map.entry(new.clone()).or_insert_with(|| old.clone());
                }
                at = parents.get(class).copied().flatten();
            }
            out.insert(model.name.clone(), map);
        }
        Aliases(out)
    }

    fn is_empty(&self) -> bool {
        self.0.values().all(HashMap::is_empty)
    }

    fn any(&self, name: &Symbol) -> bool {
        self.0.values().any(|m| m.contains_key(name))
    }

    fn is_model(&self, class: &ClassId) -> bool {
        self.0.contains_key(class)
    }
}

/// Rename every alias a call names on a model it is proved to be made on.
pub fn apply_alias_attribute_keys(app: &mut App) {
    let aliases = Aliases::of(app);
    if aliases.is_empty() {
        return;
    }
    super::for_each_owned_hook_body(app, &mut |owner, body| rename(body, owner, &aliases));
    super::for_each_view_and_test_body(app, &mut |body| rename(body, None, &aliases));
    for model in &mut app.models {
        for item in &mut model.body {
            // Rails evaluates an association's scope on its target's relation.
            if let ModelBodyItem::Association {
                assoc:
                    Association::BelongsTo { target, scope: Some(scope), .. }
                    | Association::HasMany { target, scope: Some(scope), .. }
                    | Association::HasOne { target, scope: Some(scope), .. },
                ..
            } = item
            {
                rename(scope, Some(target), &aliases);
            }
        }
    }
}

/// The sites [`apply_alias_attribute_keys`] cannot rename: a listed call naming a declared alias on a receiver it
/// can't place on a model.
pub(crate) fn unresolved(app: &App) -> Vec<Diagnostic> {
    let aliases = Aliases::of(app);
    if aliases.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    super::for_each_owned_hook_body_ref(app, &mut |owner, body| survey(body, owner, &aliases, &mut spans));
    super::for_each_view_and_test_body_ref(app, &mut |body| survey(body, None, &aliases, &mut spans));
    for assoc in app.models.iter().flat_map(|m| m.associations()) {
        if let Association::BelongsTo { target, scope: Some(scope), .. }
        | Association::HasMany { target, scope: Some(scope), .. }
        | Association::HasOne { target, scope: Some(scope), .. } = assoc
        {
            survey(scope, Some(target), &aliases, &mut spans);
        }
    }
    let mut seen = HashSet::default();
    spans
        .into_iter()
        .filter(|span| seen.insert(*span))
        .map(|span| {
            Diagnostic::unsupported(
                span,
                None,
                "alias_attribute",
                "an attribute alias named here on a receiver whose model isn't known, or keyed under a table in a nested condition, so its column can't be put in its place",
            )
        })
        .collect()
}

/// An attribute a listed call names: its argument's index, its entry's when it is a Hash key, and the name.
type Named = (usize, Option<usize>, Symbol);

/// Each attribute name a call's arguments give, when the call is one of the lists.
fn attribute_names(method: &str, args: &[Expr]) -> Vec<Named> {
    let (conditions, columns, attribute) = (CONDITIONS.contains(&method), COLUMNS.contains(&method), ATTRIBUTE.contains(&method));
    let sql = matches!(method, "order" | "reorder");
    let mut out = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        match &*arg.node {
            ExprNode::Hash { entries, .. } if conditions || columns => {
                for (entry, (key, _)) in entries.iter().enumerate() {
                    if let Some(name) = name(key) {
                        out.push((index, Some(entry), name));
                    }
                }
            }
            ExprNode::Lit { value: Literal::Str { .. } } if sql => {}
            _ if columns || (attribute && index == 0) => out.extend(name(arg).map(|name| (index, None, name))),
            _ => {}
        }
    }
    out
}

fn name(expr: &Expr) -> Option<Symbol> {
    match &*expr.node {
        ExprNode::Lit { value: Literal::Sym { value } } => Some(value.clone()),
        ExprNode::Lit { value: Literal::Str { value } } => Some(Symbol::from(value.as_str())),
        _ => None,
    }
}

/// Whether a condition keys a declared alias under a table (`where(widgets: { name: … })`).
fn nests_an_alias(method: &str, args: &[Expr], aliases: &Aliases) -> bool {
    CONDITIONS.contains(&method)
        && args.iter().any(|arg| match &*arg.node {
            ExprNode::Hash { entries, .. } => entries.iter().any(|(_, value)| match &*value.node {
                ExprNode::Hash { entries, .. } => entries.iter().any(|(key, _)| name(key).is_some_and(|n| aliases.any(&n))),
                _ => false,
            }),
            _ => false,
        })
}

/// The model a call is made on: proved, proved to be something else, or not known.
enum Receiver {
    Model(ClassId),
    Other,
    Unknown,
}

/// A call that names a declared alias: the names it gives, and what it is made on.
fn site(expr: &Expr, owner: Option<&ClassId>, aliases: &Aliases) -> Option<(Vec<Named>, Receiver)> {
    let ExprNode::Send { recv, method, args, .. } = &*expr.node else { return None };
    let names = attribute_names(method.as_str(), args);
    if !names.iter().any(|(.., name)| aliases.any(name)) {
        return None;
    }
    Some((names, model_of(recv.as_ref(), owner, aliases)))
}

fn rename(expr: &mut Expr, owner: Option<&ClassId>, aliases: &Aliases) {
    expr.node.for_each_child_mut(&mut |c| rename(c, owner, aliases));
    let Some((names, Receiver::Model(model))) = site(expr, owner, aliases) else { return };
    let map = &aliases.0[&model];
    let ExprNode::Send { args, .. } = &mut *expr.node else { unreachable!("a site is a call") };
    for (index, entry, name) in names {
        let Some(column) = map.get(&name) else { continue };
        let slot = match entry {
            Some(entry) => {
                let ExprNode::Hash { entries, .. } = &mut *args[index].node else { unreachable!("a key is a Hash's") };
                &mut entries[entry].0
            }
            None => &mut args[index],
        };
        match &mut *slot.node {
            ExprNode::Lit { value: Literal::Sym { value } } => *value = column.clone(),
            ExprNode::Lit { value: Literal::Str { value } } => *value = column.as_str().to_string(),
            _ => unreachable!("a name is a Symbol or String"),
        }
    }
}

fn survey(expr: &Expr, owner: Option<&ClassId>, aliases: &Aliases, unresolved: &mut Vec<Span>) {
    expr.node.for_each_child(&mut |c| survey(c, owner, aliases, unresolved));
    let nested = matches!(&*expr.node, ExprNode::Send { method, args, .. } if nests_an_alias(method.as_str(), args, aliases));
    if nested || matches!(site(expr, owner, aliases), Some((_, Receiver::Unknown))) {
        unresolved.push(expr.span);
    }
}

/// What a call on `recv` is made on.
fn model_of(recv: Option<&Expr>, owner: Option<&ClassId>, aliases: &Aliases) -> Receiver {
    // A receiverless call is made on its body's own `self`: a model's, a view's or a test's, or, in any other
    // class's body, possibly a model's (a concern's method runs on the model including it).
    let own = || match owner {
        Some(id) if aliases.is_model(id) => Receiver::Model(id.clone()),
        Some(_) => Receiver::Unknown,
        None => Receiver::Other,
    };
    let Some(recv) = recv else { return own() };
    match &*recv.node {
        ExprNode::SelfRef => return own(),
        ExprNode::Const { path } => {
            let name = ClassId(Symbol::from(path.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("::")));
            return if aliases.is_model(&name) { Receiver::Model(name) } else { Receiver::Other };
        }
        _ => {}
    }
    let typed = recv.ty.as_ref().map_or(Receiver::Unknown, |ty| of_ty(ty, aliases));
    if let Receiver::Model(_) = typed {
        return typed;
    }
    // A chain link whose type the analyzer left open (`where.not`): the chain's root.
    match &*recv.node {
        ExprNode::Send { recv: inner, method, .. }
            if CONDITIONS.contains(&method.as_str()) || COLUMNS.contains(&method.as_str()) || matches!(method.as_str(), "all" | "limit" | "offset" | "distinct" | "unscope" | "includes" | "joins" | "left_joins" | "preload" | "eager_load") =>
        {
            model_of(inner.as_ref(), owner, aliases)
        }
        _ => typed,
    }
}

fn of_ty(ty: &Ty, aliases: &Aliases) -> Receiver {
    match ty {
        Ty::Class { id, .. } | Ty::Relation { of: id } if aliases.is_model(id) => Receiver::Model(id.clone()),
        Ty::Array { elem } => of_ty(elem, aliases),
        Ty::Union { variants } => {
            let mut kinds = variants.iter().filter(|v| !matches!(v, Ty::Nil)).map(|v| of_ty(v, aliases));
            let first = kinds.next().unwrap_or(Receiver::Other);
            kinds.fold(first, |a, b| match (a, b) {
                (Receiver::Model(a), Receiver::Model(b)) if a == b => Receiver::Model(a),
                (Receiver::Other, Receiver::Other) => Receiver::Other,
                _ => Receiver::Unknown,
            })
        }
        Ty::Var { .. } | Ty::Untyped | Ty::SelfInstance => Receiver::Unknown,
        _ => Receiver::Other,
    }
}
