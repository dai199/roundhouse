//! The Ruby lane of `support/direct_route_order_app.rs`.

use super::direct_route_order_app::{DIRECT_LAST, ROUTE_LAST, SCRIPT, app};

#[test]
fn a_direct_helper_after_its_route_replaces_the_route_helper() {
    let run = app(true).run_ruby(SCRIPT);
    run.assert_passes();
    assert_eq!(run.stdout.trim_end(), DIRECT_LAST, "{}", run.stdout);
}

#[test]
fn a_route_after_a_direct_helper_replaces_it() {
    let run = app(false).run_ruby(SCRIPT);
    run.assert_passes();
    assert_eq!(run.stdout.trim_end(), ROUTE_LAST, "{}", run.stdout);
}
