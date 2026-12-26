//! The Ruby half of `support/run_callbacks_app.rs`.

use super::run_callbacks_app::{app, script};

#[test]
fn a_record_s_callbacks_run_from_outside_as_rails_runs_them() {
    let run = app().run_ruby(&script());
    run.assert_passes();
    assert!(run.stdout.contains("callbacks passed"), "{}", run.stdout);
}
