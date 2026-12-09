//! `each.with_index` compiled natively; the Ruby-lane twin is
//! `emit_and_run/each_with_index.rs`.

use super::each_with_index_contract as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn each_with_index_offset_answers_as_ruby_natively() {
    let run = contract::overlay().run_spinel(contract::ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("each.with_index contract passed"), "{}", run.stdout);
}
