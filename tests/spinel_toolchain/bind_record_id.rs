//! The Spinel lane of `emit_and_run::bind_record_id`.

use super::bind_record_id_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_record_binds_as_its_id_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
