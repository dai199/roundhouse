//! The native half of `emit_and_run::serializable_resource_as_json`: a
//! resource's `scope:`, `scope_name:` and json root, compiled with Spinel.

use super::serializable_resource_scope_app as resource_scope;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_serializable_resource_passes_its_scope_natively() {
    let run = resource_scope::overlay().run_spinel_with_db(resource_scope::ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("resource scope OK"), "stdout:\n{}\nstderr:\n{}", run.stdout, run.stderr);
}
