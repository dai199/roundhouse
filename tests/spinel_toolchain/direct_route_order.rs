//! The native half of `emit_and_run::direct_route_order`.

use super::direct_route_order_app::{DIRECT_LAST, ROUTE_LAST, SCRIPT, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_direct_helper_after_its_route_replaces_the_route_helper_natively() {
    let run = app(true).run_spinel(SCRIPT);
    run.assert_passes();
    assert_eq!(run.stdout.trim_end(), DIRECT_LAST, "{}", run.stdout);
}

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_route_after_a_direct_helper_replaces_it_natively() {
    let run = app(false).run_spinel(SCRIPT);
    run.assert_passes();
    assert_eq!(run.stdout.trim_end(), ROUTE_LAST, "{}", run.stdout);
}
