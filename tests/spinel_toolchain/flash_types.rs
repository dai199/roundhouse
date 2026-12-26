//! `add_flash_types` in the Spinel binary (roundhouse#1209); the Ruby twin is `tests/emit_and_run/flash_types.rs`.

use super::flash_types_app;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_declared_flash_type_is_what_rails_makes_of_it() {
    flash_types_app::app().run_spin_test(flash_types_app::TEST_PATH).assert_passes();
}
