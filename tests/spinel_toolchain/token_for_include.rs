//! `include ActiveRecord::TokenFor` in the Spinel binary (roundhouse#2642); the Ruby twin is
//! `tests/emit_and_run/token_for_include.rs`.

use super::token_for_include_app;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_model_that_includes_token_for_itself_reads_rails_tokens() {
    let run = token_for_include_app::app().run_spinel_with_db(token_for_include_app::SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("PASS token_for"), "{}", run.stdout);
}
