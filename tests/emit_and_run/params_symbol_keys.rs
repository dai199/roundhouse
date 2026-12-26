use super::params_symbol_keys_app::{TEST, app};

#[test]
fn a_controllers_params_are_found_by_symbol_keys() {
    app().run_test(TEST).assert_passes();
}
