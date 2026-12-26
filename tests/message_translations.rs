//! `message: I18n.t("…")` in a validation: the text is the default locale's or its fallback's, and one that cannot be
//! known while compiling keeps the rule's default message, with a warning. The texts are Rails 8.1.4's.

use std::collections::HashMap;
use std::path::PathBuf;

use roundhouse::diagnostic::Severity;

const SCHEMA: &str = "ActiveRecord::Schema.define(version: 1) do\n  create_table :notes do |t|\n    t.string :title\n  end\nend\n";
const BASE: &str = "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n";
const EN: &str = "en:\n  errors:\n    gone: \"gone in English\"\n    named: \"for %{person}\"\n    short: \"needs %{count}\"\n";
const TITLED: &str = "module Titled\n  extend ActiveSupport::Concern\n\n  included do\n    validates :title, presence: { message: I18n.t(\"errors.gone\") }\n  end\nend\n";
const FR: &str = "fr:\n  errors:\n    here: \"ici\"\n";

fn config(settings: &str) -> String {
    format!("module Notes\n  class Application < Rails::Application\n{settings}  end\nend\n")
}

/// The message of `Note`'s one rule, and the warnings about it.
fn message(note: &str, application: &str, production: &str) -> (Option<String>, Vec<String>) {
    let (rule, warned) = rule(note, application, production);
    (rule.message, warned)
}

fn rule(note: &str, application: &str, production: &str) -> (roundhouse::dialect::Validation, Vec<String>) {
    let tree: HashMap<PathBuf, Vec<u8>> = [
        ("db/schema.rb", SCHEMA),
        ("app/models/application_record.rb", BASE),
        ("app/models/note.rb", note),
        ("app/models/concerns/titled.rb", TITLED),
        ("config/application.rb", application),
        ("config/environments/production.rb", production),
        ("config/locales/en.yml", EN),
        ("config/locales/fr.yml", FR),
    ]
    .into_iter()
    .map(|(path, text)| (PathBuf::from(path), text.as_bytes().to_vec()))
    .collect();
    let (app, diags) = roundhouse::ingest::prism::scope(|| roundhouse::ingest::ingest_app_from_tree(tree).expect("ingests"));
    let model = app.models.iter().find(|m| m.name.0.as_str() == "Note").expect("Note");
    let rule = model.validations().next().expect("the rule").clone();
    let warned = diags.into_iter().filter(|d| d.severity == Severity::Warning && d.message.contains("message")).map(|d| d.message).collect();
    (rule, warned)
}

fn note(key: &str) -> String {
    format!("class Note < ApplicationRecord\n  validates :title, presence: {{ message: I18n.t(\"{key}\") }}\nend\n")
}

const FRENCH: &str = "    config.i18n.default_locale = :fr\n";
const NO_SETTINGS: &str = "Rails.application.configure do\nend\n";

#[test]
fn a_key_is_read_in_the_default_locale_as_i18n_splits_it() {
    let (text, warned) = message(&note("errors..here."), &config(FRENCH), NO_SETTINGS);
    assert_eq!(text.as_deref(), Some("ici"), "{warned:#?}");
}

#[test]
fn a_key_only_the_fallback_has_is_the_fallbacks() {
    let fallbacks = config(&format!("{FRENCH}    config.i18n.fallbacks = [:en]\n"));
    let (text, warned) = message(&note("errors.gone"), &fallbacks, NO_SETTINGS);
    assert_eq!(text.as_deref(), Some("gone in English"), "{warned:#?}");
    let (text, warned) = message(&note("errors.gone"), &config(FRENCH), NO_SETTINGS);
    assert_eq!(text.as_deref(), Some("Translation missing: fr.errors.gone"), "{warned:#?}");
}

#[test]
fn a_text_one_environment_alone_has_is_reported() {
    let production = "Rails.application.configure do\n  config.i18n.fallbacks = [:en]\nend\n";
    let (text, warned) = message(&note("errors.gone"), &config(FRENCH), production);
    assert_eq!(text, None);
    assert!(warned.iter().any(|w| w.contains("another environment")), "{warned:#?}");
}

#[test]
fn a_value_the_rule_does_not_give_is_reported() {
    let (text, warned) = message(&note("errors.named"), &config(""), NO_SETTINGS);
    assert_eq!(text, None);
    assert!(warned.iter().any(|w| w.contains("does not fill in")), "{warned:#?}");
}

#[test]
fn the_models_own_i18n_is_not_read_as_the_catalog() {
    let own = "class Note < ApplicationRecord\n  module I18n\n    def self.t(key) = \"my #{key}\"\n  end\n\n  validates :title, presence: { message: I18n.t(\"errors.gone\") }\nend\n";
    let (text, warned) = message(own, &config(""), NO_SETTINGS);
    assert_eq!(text, None);
    assert!(!warned.is_empty(), "the default message is reported");
}

#[test]
fn a_concerns_message_is_read_too() {
    let (text, warned) = message("class Note < ApplicationRecord\n  include Titled\nend\n", &config(""), NO_SETTINGS);
    assert_eq!(text.as_deref(), Some("gone in English"), "{warned:#?}");
}

#[test]
fn a_length_rule_gives_its_count() {
    let length = "class Note < ApplicationRecord\n  validates :title, length: { minimum: 3, message: I18n.t(\"errors.short\") }\nend\n";
    let (rule, warned) = rule(length, &config(""), NO_SETTINGS);
    assert!(
        matches!(rule.rules.as_slice(), [roundhouse::dialect::ValidationRule::Length { message: Some(m), .. }] if m == "needs %{count}"),
        "{:?} {warned:#?}",
        rule.rules
    );
    let (text, warned) = message(&note("errors.short"), &config(""), NO_SETTINGS);
    assert_eq!(text, None);
    assert!(!warned.is_empty(), "a presence rule has no count");
}
