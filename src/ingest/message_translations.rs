//! `validates :name, presence: { message: I18n.t("errors.taken") }`: Rails evaluates the call as the class loads, so every
//! error of the rule has the default locale's text. Written into the validation once the locale files are read, as a
//! String `message:` is.

use crate::app::App;
use crate::dialect::{ModelBodyItem, ValidationRule};
use crate::i18n::{Catalog, Translate, Translation};

pub(super) fn write_messages(app: &mut App) {
    let catalog = app.i18n.clone();
    for item in app.models.iter_mut().flat_map(|m| &mut m.body) {
        let ModelBodyItem::Validation { validation, span, .. } = item else { continue };
        let Some(key) = validation.message_translation.take() else { continue };
        let text = match text_of(&catalog, &key, matches!(validation.rules.as_slice(), [ValidationRule::Length { .. }])) {
            Ok(text) => text,
            Err(why) => {
                let mut gap = crate::diagnostic::Diagnostic::unsupported(
                    *span,
                    None,
                    format!("validates :{}, message:", validation.attribute),
                    format!("the translation `{key}` {why}; the rule runs with its default message"),
                );
                gap.severity = crate::diagnostic::Severity::Warning;
                super::prism::push(gap);
                continue;
            }
        };
        match validation.rules.as_mut_slice() {
            [ValidationRule::Length { message, .. }] => *message = Some(text),
            _ => validation.message = Some(text),
        }
    }
}

/// What `I18n.t(key)` answers as the class loads, in the default locale and then its fallbacks.
fn text_of(catalog: &Catalog, key: &str, length: bool) -> Result<String, String> {
    // As I18n splits it: an empty part names nothing.
    let key = key.split('.').filter(|part| !part.is_empty()).collect::<Vec<_>>().join(".");
    let call = Translate { key, ..Default::default() };
    let mut text: Option<String> = None;
    for variant in catalog.variants(std::slice::from_ref(&catalog.locale)) {
        let answer = match catalog.resolve_in(&variant.locale, variant.fallbacks.as_deref(), &call)? {
            Translation::One(text) => text,
            Translation::Missing { key, .. } => format!("Translation missing: {key}"),
            Translation::Plural { .. } => return Err("has plural forms".to_string()),
        };
        if text.as_ref().is_some_and(|t| *t != answer) {
            return Err("is another text in another environment".to_string());
        }
        text = Some(answer);
    }
    let text = text.ok_or("has no locale to be read in")?;
    // What the rule fills in; another name would stay as it is written, as an unread option does.
    let filled = |name: &str| matches!(name, "value" | "attribute" | "model") || (length && name == "count");
    let known = crate::i18n::pieces(&text).is_ok_and(|p| p.iter().all(|p| !matches!(p, crate::i18n::Piece::Name(n) if !filled(n))));
    if known { Ok(text) } else { Err("names a value the rule does not fill in".to_string()) }
}
