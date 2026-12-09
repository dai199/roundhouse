//! The Ruby half of `support/relation_block_select.rs`.

use super::relation_block_select_contract as contract;

#[test]
fn a_parameter_only_block_selected_takes_loaded_records() {
    let run = contract::overlay().run_ruby(contract::SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("relation block select passed"), "{}", run.stdout);
}
