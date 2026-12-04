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
use crate::diagnostic::Diagnostic;
use crate::expr::{Expr, ExprNode, Literal};
use crate::ident::{ClassId, Symbol};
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
    super::for_each_owned_hook_body(app, &mut |owner, body| walk(body, owner, &aliases, &mut |_| {}));
    for_each_unowned_body(app, &mut |body| walk(body, None, &aliases, &mut |_| {}));
}

/// The sites [`apply_alias_attribute_keys`] cannot rename: a listed call naming a declared alias on a receiver it
/// can't place on a model.
pub(crate) fn unresolved(app: &App) -> Vec<Diagnostic> {
    let aliases = Aliases::of(app);
    if aliases.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    // On clones: the walk renames as it goes, and a renamed key is no longer an alias.
    super::for_each_owned_hook_body_ref(app, &mut |owner, body| {
        walk(&mut body.clone(), owner, &aliases, &mut |span| spans.push(span))
    });
    for_each_unowned_body_ref(app, &mut |body| walk(&mut body.clone(), None, &aliases, &mut |span| spans.push(span)));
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

/// Views and test modules, and association scopes: no owner whose receiverless calls are its model's.
fn for_each_unowned_body(app: &mut App, f: &mut impl FnMut(&mut Expr)) {
    for view in &mut app.views {
        f(&mut view.body);
    }
    for tm in &mut app.test_modules {
        super::for_each_test_module_body(tm, f);
    }
    for model in &mut app.models {
        for item in &mut model.body {
            if let Some(scope) = association_scope(item) {
                f(scope);
            }
        }
    }
}

fn for_each_unowned_body_ref(app: &App, f: &mut impl FnMut(&Expr)) {
    for view in &app.views {
        f(&view.body);
    }
    for tm in &app.test_modules {
        super::for_each_test_module_body_ref(tm, f);
    }
    for model in &app.models {
        for item in &model.body {
            let mut item = item.clone();
            if let Some(scope) = association_scope(&mut item) {
                f(scope);
            }
        }
    }
}

fn association_scope(item: &mut crate::dialect::ModelBodyItem) -> Option<&mut Expr> {
    use crate::dialect::{Association, ModelBodyItem};
    match item {
        ModelBodyItem::Association { assoc: Association::HasMany { scope: Some(e), .. } | Association::HasOne { scope: Some(e), .. }, .. } => Some(e),
        _ => None,
    }
}

fn walk(expr: &mut Expr, owner: Option<&ClassId>, aliases: &Aliases, unresolved: &mut impl FnMut(crate::span::Span)) {
    expr.node.for_each_child_mut(&mut |c| walk(c, owner, aliases, unresolved));
    let span = expr.span;
    let ExprNode::Send { recv, method, args, .. } = &mut *expr.node else { return };
    let method = method.as_str();
    let (conditions, columns, attribute) =
        (CONDITIONS.contains(&method), COLUMNS.contains(&method), ATTRIBUTE.contains(&method));
    if !(conditions || columns || attribute) {
        return;
    }
    // Only a call that names an alias at all needs its model.
    let mut named = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        match &*arg.node {
            ExprNode::Hash { entries, .. } if conditions || columns => {
                for (key, _) in entries {
                    if let ExprNode::Lit { value: Literal::Sym { value } } = &*key.node
                        && aliases.any(value)
                    {
                        named.push(value.clone());
                    }
                }
            }
            ExprNode::Lit { value: Literal::Sym { value } } if (columns || (attribute && index == 0)) && aliases.any(value) => {
                named.push(value.clone())
            }
            ExprNode::Lit { value: Literal::Str { value } } if attribute && index == 0 && aliases.any(&Symbol::from(value.as_str())) => {
                named.push(Symbol::from(value.as_str()))
            }
            _ => {}
        }
    }
    if named.is_empty() {
        return;
    }
    let Some(model) = model_of(recv.as_ref(), owner, aliases) else {
        unresolved(span);
        return;
    };
    let Some(map) = aliases.0.get(&model).filter(|m| named.iter().any(|n| m.contains_key(n))) else { return };
    for (index, arg) in args.iter_mut().enumerate() {
        match &mut *arg.node {
            ExprNode::Hash { entries, .. } if conditions || columns => {
                for (key, _) in entries {
                    if let ExprNode::Lit { value: Literal::Sym { value } } = &mut *key.node
                        && let Some(column) = map.get(value)
                    {
                        *value = column.clone();
                    }
                }
            }
            ExprNode::Lit { value: Literal::Sym { value } } if columns || (attribute && index == 0) => {
                if let Some(column) = map.get(value) {
                    *value = column.clone();
                }
            }
            ExprNode::Lit { value: Literal::Str { value } } if attribute && index == 0 => {
                if let Some(column) = map.get(&Symbol::from(value.as_str())) {
                    *value = column.as_str().to_string();
                }
            }
            _ => {}
        }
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
