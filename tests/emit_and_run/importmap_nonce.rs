//! The Ruby lane of `support/importmap_nonce_app.rs`.

use super::importmap_nonce_app::{TEST, app};

#[test]
fn the_importmap_carries_the_requests_nonce() {
    app().run_test(TEST).assert_passes();
}
