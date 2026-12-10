use super::record_dup_app::{CALLBACK_SCRIPT, SCRIPT, app, callback_app};

#[test]
fn a_records_dup_is_a_new_record_without_its_key_timestamps_or_associations() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("dup passed"), "{}", run.stdout);
}

#[test]
fn an_after_initialize_push_lands_on_the_copy() {
    let run = callback_app().run_ruby(CALLBACK_SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("dup callback passed"), "{}", run.stdout);
}
