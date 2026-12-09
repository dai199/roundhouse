//! The Ruby lane of `support/helper_returned_tags_app.rs`.

use super::helper_returned_tags_app::{TEST, app};

#[test]
fn a_helpers_tag_is_markup() {
    app().run_test(TEST).assert_passes();
}
