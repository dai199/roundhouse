//! The native half of `emit_and_run::view_begin_rescue`.

use super::view_begin_rescue_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_views_begin_and_loop_write_what_stands_inside_natively() {
    app().run_spin_test(TEST).assert_passes();
}
