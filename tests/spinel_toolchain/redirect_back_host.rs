//! The Spinel lane of `emit_and_run::redirect_back_host`.

use super::redirect_back_host_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn redirect_back_checks_the_referers_host_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
