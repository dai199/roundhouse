use super::view_begin_rescue_app::{TEST, app};

#[test]
fn a_views_begin_and_loop_write_what_stands_inside() {
    app().run_test(TEST).assert_passes();
}
