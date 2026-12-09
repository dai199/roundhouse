//! The Spinel lane of `emit_and_run::helper_returned_tags`.

use super::helper_returned_tags_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_helpers_tag_is_markup_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
