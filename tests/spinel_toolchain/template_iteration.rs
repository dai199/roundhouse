//! The Spinel lane of `emit_and_run::template_iteration`.

use super::template_iteration_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn an_iteration_block_writes_its_markup_into_the_page_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
