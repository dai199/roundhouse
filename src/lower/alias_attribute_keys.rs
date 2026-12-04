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
//! - a receiverless call or `self`, in one of a model's own bodies;
//! - a constant naming a model;
//! - a receiver typed as a model, a relation of one, or an array of one;
//! - the receiver of a chain link whose own type isn't known
//!   (`where.not(name: …)`), by the chain's root.
//!
//! Only a Symbol key or argument is renamed: a String in `order`, `select`
//! or `where` is SQL text. A listed call that names a declared alias on a
//! receiver none of the above proves is reported ([`unresolved`], in
//! `check`): the column would be one the table doesn't have.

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
            if let ModelBodyItem::Association { assoc: Association::HasMany { scope: Some(scope), .. } | Association::HasOne { scope: Some(scope), .. }, .. } = item {
                rename(scope, None, &aliases);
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
        if let Association::HasMany { scope: Some(scope), .. } | Association::HasOne { scope: Some(scope), .. } = assoc {
            survey(scope, None, &aliases, &mut spans);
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
                "an attribute alias named here on a receiver that isn't known to be its model, so its column can't be put in its place",
            )
        })
        .collect()
}

/// An attribute a listed call names: its argument's index, its entry's when it is a Hash key, and the name.
type Named = (usize, Option<usize>, Symbol);

/// Each attribute name a call's arguments give, when the call is one of the lists.
fn attribute_names(method: &str, args: &[Expr]) -> Vec<Named> {
    let (conditions, columns, attribute) = (CONDITIONS.contains(&method), COLUMNS.contains(&method), ATTRIBUTE.contains(&method));
    let mut out = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        match &*arg.node {
            ExprNode::Hash { entries, .. } if conditions || columns => {
                for (entry, (key, _)) in entries.iter().enumerate() {
                    if let ExprNode::Lit { value: Literal::Sym { value } } = &*key.node {
                        out.push((index, Some(entry), value.clone()));
                    }
                }
            }
            ExprNode::Lit { value: Literal::Sym { value } } if columns || (attribute && index == 0) => out.push((index, None, value.clone())),
            ExprNode::Lit { value: Literal::Str { value } } if attribute && index == 0 => out.push((index, None, Symbol::from(value.as_str()))),
            _ => {}
        }
    }
    out
}

/// A call that names a declared alias: the names it gives, and the aliases of the model it is proved to be made on
/// (`None` when it isn't).
fn site<'a>(expr: &Expr, owner: Option<&ClassId>, aliases: &'a Aliases) -> Option<(Vec<Named>, Option<&'a HashMap<Symbol, Symbol>>)> {
    let ExprNode::Send { recv, method, args, .. } = &*expr.node else { return None };
    let names = attribute_names(method.as_str(), args);
    if !names.iter().any(|(.., name)| aliases.any(name)) {
        return None;
    }
    Some((names, model_of(recv.as_ref(), owner, aliases).map(|model| &aliases.0[&model])))
}

fn rename(expr: &mut Expr, owner: Option<&ClassId>, aliases: &Aliases) {
    expr.node.for_each_child_mut(&mut |c| rename(c, owner, aliases));
    let Some((names, Some(map))) = site(expr, owner, aliases) else { return };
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
    if let Some((_, None)) = site(expr, owner, aliases) {
        unresolved.push(expr.span);
    }
}

/// The model a call on `recv` is made on, when it is proved.
fn model_of(recv: Option<&Expr>, owner: Option<&ClassId>, aliases: &Aliases) -> Option<ClassId> {
    let Some(recv) = recv else { return owner.filter(|o| aliases.is_model(o)).cloned() };
    match &*recv.node {
        ExprNode::SelfRef => return owner.filter(|o| aliases.is_model(o)).cloned(),
        ExprNode::Const { path } => {
            let name = ClassId(Symbol::from(path.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("::")));
            return aliases.is_model(&name).then_some(name);
        }
        _ => {}
    }
    if let Some(model) = recv.ty.as_ref().and_then(|ty| model_of_ty(ty, aliases)) {
        return Some(model);
    }
    // A chain link whose type the analyzer left open (`where.not`): the chain's root.
    match &*recv.node {
        ExprNode::Send { recv: inner, method, .. }
            if CONDITIONS.contains(&method.as_str()) || COLUMNS.contains(&method.as_str()) || matches!(method.as_str(), "all" | "limit" | "offset" | "distinct" | "unscope" | "includes" | "joins" | "left_joins" | "preload" | "eager_load") =>
        {
            model_of(inner.as_ref(), owner, aliases)
        }
        _ => None,
    }
}

fn model_of_ty(ty: &Ty, aliases: &Aliases) -> Option<ClassId> {
    match ty {
        Ty::Class { id, .. } | Ty::Relation { of: id } if aliases.is_model(id) => Some(id.clone()),
        Ty::Array { elem } => model_of_ty(elem, aliases),
        Ty::Union { variants } => {
            let models: HashSet<ClassId> = variants.iter().filter(|v| !matches!(v, Ty::Nil)).map(|v| model_of_ty(v, aliases)).collect::<Option<_>>()?;
            (models.len() == 1).then(|| models.into_iter().next()).flatten()
        }
        _ => None,
    }
}
