//! The native half of `emit_and_run::gem_binding`.

use super::gem_binding_app as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_gems_binding_fails_only_where_it_is_made_natively() {
    let run = contract::app().run_spinel(contract::SCRIPT);
    run.assert_passes();
    assert!(run.stdout.starts_with(&format!("gizmo 0.1.0\n3\n{}\n", contract::MESSAGE)), "{}", run.stdout);
}
