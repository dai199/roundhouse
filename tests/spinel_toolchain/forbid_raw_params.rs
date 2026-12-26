//! The native half of `emit_and_run::forbid_raw_params`.

use super::forbid_raw_params_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_model_refuses_params_no_permit_answered_natively() {
    app().run_spin_test(TEST).assert_passes();
}
