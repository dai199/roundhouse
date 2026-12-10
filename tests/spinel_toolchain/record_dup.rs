//! The native half of `emit_and_run::record_dup`.

use super::record_dup_app::{SCRIPT, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_records_dup_is_a_new_record_without_its_key_timestamps_or_associations_natively() {
    let run = app().run_spinel_with_db(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("dup passed"), "{}", run.stdout);
}
