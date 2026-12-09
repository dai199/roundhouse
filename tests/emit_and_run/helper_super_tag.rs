//! The Ruby lane of `support/helper_super_tag_app.rs`.

use super::helper_super_tag_app::{TEST, app};

#[test]
fn a_helpers_super_reaches_the_framework_helper() {
    app().run_test(TEST).assert_passes();
}
