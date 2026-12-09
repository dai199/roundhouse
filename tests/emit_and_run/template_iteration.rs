//! The Ruby lane of `support/template_iteration_app.rs`.

use super::template_iteration_app::{TEST, app};

#[test]
fn an_iteration_block_writes_its_markup_into_the_page() {
    app().run_test(TEST).assert_passes();
}
