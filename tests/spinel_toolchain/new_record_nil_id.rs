//! The Spinel lane of `emit_and_run::new_record_nil_id`.

use super::new_record_nil_id_app::{SCRIPT, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_new_record_has_a_nil_id_until_saved_on_spinel() {
    app().run_spinel_with_db(SCRIPT).assert_passes();
}
