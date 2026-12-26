//! The native half of `emit_and_run::insert_all_partial_index`.

use super::insert_all_partial_index_app as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_partial_unique_index_skips_only_the_rows_it_covers_natively() {
    let run = contract::app().run_spinel_with_db(contract::DRIVER);
    run.assert_passes();
    assert_eq!(run.stdout, contract::EXPECTED, "stderr:\n{}", run.stderr);
}
