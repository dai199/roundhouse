//! #944, over `support/lone_plural_form_app.rs`.

use super::lone_plural_form_app::{app, SCRIPT};

#[test]
fn a_counted_entry_with_one_form_answers_the_counts_it_has() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("lone plural forms passed"), "{}", run.stdout);
}

/// A node with neither form is still no plural entry: I18n raises for every count.
#[test]
fn a_node_without_either_form_stays_an_error() {
    let errors = app().edit("config/locales/widgets.yml", "      one: \"just one\"\n", "      few: \"a few\"\n").check_errors();
    assert!(errors.iter().any(|e| e.contains("`widgets.lone` names a subtree")), "{errors:?}");
}
