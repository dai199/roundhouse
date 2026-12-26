use super::attribute_present_app::{app, SCRIPT};

#[test]
fn attribute_present_answers_as_rails_does() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("present passed"), "{}", run.stdout);
}

/// Its runtime is the ruby family's alone.
#[test]
fn attribute_present_is_reported_for_a_strict_target() {
    let (_, errors) = app().emit(roundhouse::project::BuildTarget::Rust);
    assert!(errors.iter().any(|e| e.contains("attribute_present?")), "{errors:#?}");
}
