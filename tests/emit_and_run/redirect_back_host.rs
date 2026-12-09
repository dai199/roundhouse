//! The Ruby lane of `support/redirect_back_host_app.rs`.

use super::redirect_back_host_app::{TEST, app};

#[test]
fn redirect_back_checks_the_referers_host() {
    app().run_test(TEST).assert_passes();
}
