//! The Spinel lane of `emit_and_run::record_clone`.

use super::record_clone_app::{app, script};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_clone_shares_its_records_attributes_on_spinel() {
    app().run_spinel_with_db(&script()).assert_passes();
}
