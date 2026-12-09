//! The Ruby lane of `support/setter_assignment_value_app.rs`, and the signature it emits.

use super::setter_assignment_value_app::{SCRIPT, app};
use roundhouse::project::BuildTarget;

#[test]
fn an_attribute_assignment_answers_its_value() {
    app().run_ruby(SCRIPT).assert_passes();
}

#[test]
fn a_gradual_attribute_assignment_is_typed_by_its_reader() {
    let (emitted, errors) = app().emit(BuildTarget::Spinel);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let rbs = std::fs::read_to_string(emitted.join("app/models/current.rbs")).expect("current.rbs");
    let line = rbs.lines().find(|l| l.contains("def self.comment=")).unwrap_or_else(|| panic!("no self.comment=:\n{rbs}"));
    assert!(!line.contains("Article"), "the class-side writer answers the assigned comment, not the article: {line}");
}
