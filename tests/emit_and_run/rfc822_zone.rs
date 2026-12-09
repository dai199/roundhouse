//! The Ruby lane of `support/rfc822_zone_app.rs`.

use super::rfc822_zone_app::{TEST, app};

#[test]
fn rfc822_is_the_time_in_the_apps_zone() {
    app().run_test(TEST).assert_passes();
}
