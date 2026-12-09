//! The Spinel lane of `emit_and_run::helper_super_tag`.

use super::helper_super_tag_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_helpers_super_reaches_the_framework_helper_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
