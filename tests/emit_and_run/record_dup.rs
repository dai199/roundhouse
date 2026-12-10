use super::record_dup_app::{SCRIPT, app};

#[test]
fn a_records_dup_is_a_new_record_without_its_key_timestamps_or_associations() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("dup passed"), "{}", run.stdout);
}
