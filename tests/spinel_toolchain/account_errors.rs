use super::account_errors_app::{app, SCRIPT};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn errors_are_written_and_a_password_cleared_as_rails_does_natively() {
    let run = app().run_spinel_with_db(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("account passed"), "{}", run.stdout);
}
