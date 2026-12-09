//! The Spinel lane of `emit_and_run::importmap_nonce`.

use super::importmap_nonce_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn the_importmap_carries_the_requests_nonce_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
