//! `include ActiveRecord::TokenFor` on a model (roundhouse#2642), and its tokens against Rails' own bytes.

use super::token_for_include_app;

#[test]
fn a_model_that_includes_token_for_itself_reads_rails_tokens() {
    let run = token_for_include_app::app().run_ruby(token_for_include_app::SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("PASS token_for"), "{}", run.stdout);
}
