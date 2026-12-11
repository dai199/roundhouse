use super::action_mailer_smtp_app::{RAILS_COMMANDS, RAILS_MESSAGE, SCRIPT, app, read_session, start_sink};

#[test]
fn an_smtp_delivery_sends_what_rails_sends() {
    let dir = super::scratch::dir("roundhouse-smtp-sink");
    let (port, out, mut sink) = start_sink(&dir);
    let port = port.to_string();
    let run = app().run_ruby_env(SCRIPT, &[("RAILS_ENV", "production"), ("SMTP_SINK_PORT", &port)]);
    // Not waited on unbounded: a run that sent nothing leaves the sink accepting.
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

#[test]
fn a_file_delivery_writes_what_mail_writes() {
    let run = super::action_mailer_smtp_app::file_app()
        .run_ruby_env(super::action_mailer_smtp_app::FILE_SCRIPT, &[("RAILS_ENV", "production")]);
    run.assert_passes();
    let (files, message) = run.stdout.split_once('\n').expect("the files, then the message");
    assert_eq!(files, "ann@blog.example,audit@blog.example,cc@blog.example");
    let message: String =
        message.split_inclusive("\r\n").filter(|l| !l.starts_with("Date: ") && !l.starts_with("Message-ID: ")).collect();
    // Not the sink's text with a blank line: SMTP's DATA ends the message with a CRLF of its own, which the file has not.
    assert_eq!(message, format!("{RAILS_MESSAGE}\r\n"));
}
