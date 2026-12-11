//! The native half of `emit_and_run::action_mailer_smtp`.

use super::action_mailer_smtp_app::{RAILS_COMMANDS, RAILS_MESSAGE, SCRIPT, app, read_session, start_sink};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn an_smtp_delivery_sends_what_rails_sends_natively() {
    let dir = super::scratch::dir("roundhouse-smtp-sink");
    let (port, out, mut sink) = start_sink(&dir);
    let port = port.to_string();
    let run = app().run_spinel_env(SCRIPT, &[("RAILS_ENV", "production"), ("SMTP_SINK_PORT", &port)]);
    for _ in 0..100 {
        if sink.try_wait().ok().flatten().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = sink.kill();
    run.assert_passes();
    let (commands, message) = read_session(&out);
    assert_eq!(commands, RAILS_COMMANDS);
    assert_eq!(message, RAILS_MESSAGE);
    let _ = std::fs::remove_dir_all(&dir);
}
