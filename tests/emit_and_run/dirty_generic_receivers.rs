use super::dirty_generic_receivers_app::{SCRIPT, app};

#[test]
fn dirtys_generic_forms_answer_on_a_record() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("dirty passed"), "{}", run.stdout);
}
