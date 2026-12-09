//! The Spinel lane of `emit_and_run::qualified_loop_constant`.

use super::qualified_loop_app::{app, LIST, SCRIPT};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_loop_over_another_class_s_constant_unrolls_on_spinel() {
    app(LIST).run_spinel(SCRIPT).assert_passes();
}
