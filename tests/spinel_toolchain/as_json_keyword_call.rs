//! The Spinel lane of `emit_and_run::as_json_keyword_call`.

use super::as_json_keyword_call_app::{TEST, app, app_runtime_comments};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn an_as_json_called_with_an_option_renders_the_key_it_adds_on_spinel() {
    app().run_spin_test(TEST).assert_passes();
}

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn nested_records_without_a_writer_go_through_the_runtime_encoder_on_spinel() {
    app_runtime_comments().run_spin_test(TEST).assert_passes();
}
