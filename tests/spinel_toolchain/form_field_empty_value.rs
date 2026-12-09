//! The Spinel lane of `emit_and_run::form_field_empty_value`.

use super::form_field_empty_value_app::{app, script};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_field_holding_an_empty_string_writes_it_on_spinel() {
    app().run_spinel_with_db(&script()).assert_passes();
}
