use super::render_json_options_app::{TEST, app};

#[test]
fn a_render_json_writes_the_columns_its_options_choose() {
    app().run_test(TEST).assert_passes();
}
