//! The Spinel lane of `emit_and_run::select_pairs_required`.

use super::select_pairs_required_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn select_options_are_rails_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
