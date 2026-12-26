//! The native half of `emit_and_run::concurrent_mutable_struct`.

use super::concurrent_mutable_struct_app as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_mutable_struct_and_its_subclass_answer_their_members_natively() {
    let run = contract::app().run_spinel(contract::SCRIPT);
    run.assert_passes();
    assert!(run.stdout.starts_with(contract::EXPECTED), "{}", run.stdout);
}
