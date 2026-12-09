//! The native half of `support/relation_block_select.rs`.

use super::relation_block_select_contract as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_parameter_only_block_selected_takes_loaded_records_natively() {
    let run = contract::overlay().run_spinel_with_db(contract::SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("relation block select passed"), "{}", run.stdout);
}
