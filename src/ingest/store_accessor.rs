//! `store_accessor :col, :key, …` over a JSON column: a reader and a writer
//! per key, written into the model as the Ruby Rails runs.
//!
//! Rails 8.1 (`ActiveRecord::Store`) defines both through the column type's
//! accessor. A `json`/`jsonb` column's is `StringKeyedHashAccessor` and a
//! `store :col, coder: JSON` column's is `IndifferentHashAccessor`; for a key
//! written as a Symbol, both read and write the Hash by its String:
//!
//! ```ruby
//! def theme
//!   self.preferences = {} if preferences.nil?
//!   preferences["theme"]
//! end
//!
//! def theme=(value)
//!   self.preferences = {} if preferences.nil?
//!   preferences["theme"] = value if value != preferences["theme"]
//! end
//! ```
//!
//! (`prepare` assigns the new Hash before either touches it, so reading a key
//! of a nil column makes it `{}`, as in Rails.) Written as source, the methods
//! are typed by the analyzer and lowered by every target like the app's own;
//! the column's reader and writer already hold its decoded value, so a key
//! written in place is saved. The declaration stays in the body for the
//! passes that read the stored keys (`params_wrapper`, `as_json_record`), and
//! [`claims`] answers for it in the unclaimed report.
//!
//! Not expanded, and so still reported: `serialize :col, coder: JSON` (Rails
//! turns its value into a HashWithIndifferentAccess the first time an accessor
//! runs), a coder class, YAML, any other column, a splatted or computed key
//! list, and an option other than a literal `prefix:` / `suffix:`. The per-key
//! dirty methods (`theme_changed?`, `saved_change_to_theme?`, …) and
//! `stored_attributes` are not written: a call to one is reported where it is
//! made.
use std::fmt::Write;

use crate::App;
use crate::dialect::{MethodDef, Model, ModelBodyItem};
use crate::expr::{Expr, ExprNode, Literal};
use crate::lower::column_slot::ColumnSlot;
use crate::schema::Schema;
use crate::span::Span;

/// Whether the model's `store_accessor` `expr` is one this pass expands.
pub(crate) fn claims(model: &Model, schema: &Schema, expr: &Expr) -> bool {
    accessors(model, schema, expr).is_some()
}

/// The reader and writer per key of a `store_accessor` this pass expands, as Ruby source.
fn accessors(model: &Model, schema: &Schema, expr: &Expr) -> Option<String> {
    let ExprNode::Send { recv: None, method, args, block: None, .. } = &*expr.node else { return None };
    if method.as_str() != "store_accessor" {
        return None;
    }
    let (first, rest) = args.split_first()?;
    let ExprNode::Lit { value: Literal::Sym { value: column } } = &*first.node else { return None };
    if !identifier(column.as_str()) || !json_column(model, schema, column) {
        return None;
    }
    let (keys, options): (&[Expr], &[(Expr, Expr)]) = match rest.split_last().map(|(last, keys)| (&*last.node, keys)) {
        Some((ExprNode::Hash { entries, .. }, keys)) => (keys, entries),
        _ => (rest, &[]),
    };
    let mut prefix = String::new();
    let mut suffix = String::new();
    for (key, value) in options {
        let ExprNode::Lit { value: Literal::Sym { value: key } } = &*key.node else { return None };
        // Rails: a String or Symbol names the affix, `true` is the column's name, anything else none.
        let affix = match &*value.node {
            ExprNode::Lit { value: Literal::Sym { value } } => Some(value.as_str().to_string()),
            ExprNode::Lit { value: Literal::Str { value } } => Some(value.clone()),
            ExprNode::Lit { value: Literal::Bool { value: true } } => Some(column.as_str().to_string()),
            ExprNode::Lit { value: Literal::Bool { value: false } | Literal::Nil } => None,
            _ => return None,
        };
        match key.as_str() {
            "prefix" => prefix = affix.map(|a| format!("{a}_")).unwrap_or_default(),
            "suffix" => suffix = affix.map(|a| format!("_{a}")).unwrap_or_default(),
            _ => return None,
        }
    }
    // Rails flattens the key list, so `[:locale]` names one key too.
    let mut names = Vec::new();
    for key in keys {
        names.extend(super::controller_macro_synth::expr_symbol_list(key)?);
    }
    if names.is_empty() {
        return None;
    }
    let mut source = String::new();
    for key in &names {
        let key = key.as_str();
        let accessor = format!("{prefix}{key}{suffix}");
        // Written into a `def`: a name Ruby would not parse there (`:"dark-mode"`) is defined by Rails through
        // `define_method`, and stays unexpanded here.
        if !identifier(key) || !identifier(&accessor) {
            return None;
        }
        write!(
            source,
            "def {accessor}\n  self.{column} = {{}} if {column}.nil?\n  {column}[{key:?}]\nend\n\n\
             def {accessor}=(value)\n  self.{column} = {{}} if {column}.nil?\n  {column}[{key:?}] = value if value != {column}[{key:?}]\nend\n\n"
        )
        .unwrap();
    }
    Some(source)
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c == '_' || c.is_ascii_lowercase()) && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// A column whose reader answers the decoded Hash a String key reads as Rails' accessor does: a `store :col, coder:
/// JSON` column, or a `json`/`jsonb` column of its own (not `serialize`d, coded or `has_json`'s), as the reader the
/// emit writes classifies it.
fn json_column(model: &Model, schema: &Schema, column: &crate::ident::Symbol) -> bool {
    let Some(col) = schema.tables.get(&model.table.0).and_then(|t| t.columns.iter().find(|c| c.name == *column)) else {
        return false;
    };
    let slot = ColumnSlot::classify(col, model);
    slot.is_store() || (slot.is_json() && !slot.is_serialized() && !slot.is_coded() && !col.array)
}

/// Write each expanded declaration's reader and writer into its model, after the declaration. A method the model
/// defines itself keeps its own body (Rails defines these in a module the class includes, so the class's wins).
pub(super) fn expand(app: &mut App) {
    for model in &mut app.models {
        let mut at = 0;
        while at < model.body.len() {
            if let ModelBodyItem::Unknown { expr, .. } = &model.body[at]
                && let Some(source) = accessors(model, &app.schema, expr)
            {
                for method in methods(&source, expr.span) {
                    if !crate::lower::model_to_library::model_defines_instance_method(model, &method.name) {
                        at += 1;
                        model.body.insert(at, ModelBodyItem::Method { method, leading_comments: Vec::new(), leading_blank_line: false });
                    }
                }
            }
            at += 1;
        }
    }
}

/// The `def`s in `source`, every node at the declaration's span.
fn methods(source: &str, span: Span) -> Vec<MethodDef> {
    fn respan(e: &mut Expr, span: Span) {
        e.span = span;
        e.node.for_each_child_mut(&mut |c| respan(c, span));
    }
    let file = super::sources::path_of(span.file).unwrap_or_default();
    let parsed = super::prism::parse_silent(source.as_bytes());
    let program = parsed.node().as_program_node().expect("a generated store accessor parses");
    program
        .statements()
        .body()
        .iter()
        .map(|stmt| {
            let def = stmt.as_def_node().expect("a generated store accessor parses as a def");
            let mut method = super::model::ingest_method(&def, &file).expect("a generated store accessor ingests");
            method.name_span = span;
            respan(&mut method.body, span);
            method
        })
        .collect()
}
