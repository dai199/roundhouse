use super::as_json_keyword_call_app::{TEST, app};

#[test]
fn an_as_json_called_with_an_option_renders_the_key_it_adds() {
    app().run_test(TEST).assert_passes();
}
