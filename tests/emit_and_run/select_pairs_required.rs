//! The Ruby lane of `support/select_pairs_required_app.rs`.

use super::select_pairs_required_app::{TEST, app};

#[test]
fn select_options_are_rails() {
    app().run_test(TEST).assert_passes();
}
