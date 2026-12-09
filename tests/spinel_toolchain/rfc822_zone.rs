//! The Spinel lane of `emit_and_run::rfc822_zone`.

use super::rfc822_zone_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn rfc822_is_the_time_in_the_apps_zone_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}
