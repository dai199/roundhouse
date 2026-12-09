//! Native Spinel half of `support/insert_all_check.rs`: compiles and runs
//! `Post.insert_all!` on a CHECK-constrained table through the runtime's
//! `_insert_rows` path and checks the output against CRuby / Rails 8.1.4.

use super::insert_all_check_contract as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn check_table_insert_all_bang_runs_natively_on_spinel() {
    let run = contract::overlay().run_spinel_with_db(contract::DRIVER);
    run.assert_passes();
    assert_eq!(run.stdout, contract::EXPECTED, "stderr:\n{}", run.stderr);
}
