//! `each.with_index` on the Ruby lane; the native twin is
//! `spinel_toolchain/each_with_index.rs`.

use super::each_with_index_contract as contract;

/// `each.with_index(1)` yields the offset index, and the block's index
/// parameter leaves a method local of the same name alone.
#[test]
fn each_with_index_offset_answers_as_ruby() {
    let run = contract::overlay().run_ruby(contract::ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("each.with_index contract passed"), "{}", run.stdout);
}
