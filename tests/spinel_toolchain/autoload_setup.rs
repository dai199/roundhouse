//! The native half of `emit_and_run::autoload_setup` (#2643).

use super::autoload_setup_app::{ASSERTIONS, INITIALIZER, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_directory_pushed_under_a_namespace_runs_natively() {
    app(INITIALIZER).run_spinel(ASSERTIONS).assert_passes();
}
