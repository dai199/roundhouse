use super::required_ignored_lib_file_contract as contract;

#[test]
fn a_model_calls_a_module_it_requires_from_an_ignored_lib_directory() {
    let run = contract::overlay().run_ruby(contract::ASSERTIONS);
    run.assert_passes();
    assert_eq!(run.stdout, contract::EXPECTED, "{}", run.stderr);
}
