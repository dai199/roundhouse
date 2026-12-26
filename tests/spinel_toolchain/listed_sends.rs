//! #143, native, over `support/listed_sends_app.rs`.

use super::listed_sends_app::{app, SCRIPT};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_name_a_constant_list_spells_is_a_case_on_spinel() {
    let run = app().run_spinel(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("listed sends passed"), "{}", run.stdout);
}
