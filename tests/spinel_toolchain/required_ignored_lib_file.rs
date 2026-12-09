use super::required_ignored_lib_file_contract as contract;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_model_calls_a_module_it_requires_from_an_ignored_lib_directory_natively() {
    let run = contract::overlay().run_spinel_with_rbs(contract::ASSERTIONS);
    run.assert_passes();
    assert_eq!(run.stdout, contract::EXPECTED, "{}", run.stderr);
}
