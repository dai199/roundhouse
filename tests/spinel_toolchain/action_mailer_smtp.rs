//! The Spinel half of `emit_and_run::action_mailer_smtp`: the build does not send yet (net/smtp's `TCPSocket.open`
//! compiles to a private-method raise inside an app), so a non-test delivery raises NotImplementedError rather than
//! dropping the mail, and a test delivery still collects.

use super::action_mailer_smtp_app::app;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn an_smtp_delivery_raises_not_implemented_natively_and_a_test_delivery_collects() {
    let script = "begin\n  NoticeMailer.notice(\"ann@blog.example\").deliver_now\n  raise \"sent\"\nrescue NotImplementedError => e\n  raise e.message unless e.message == \"ActionMailer's smtp delivery is not in this Spinel build\"\nend\nputs \"refused\"\n";
    let run = app().run_spinel_env(script, &[("RAILS_ENV", "production"), ("SMTP_SINK_PORT", "1")]);
    run.assert_passes();
    assert!(run.stdout.contains("refused"), "{}", run.stdout);
    let collected = "NoticeMailer.notice(\"ann@blog.example\").deliver_now\nraise \"not collected\" unless ActionMailer::Base.deliveries.size == 1\nputs \"collected\"\n";
    let run = app().run_spinel(collected);
    run.assert_passes();
    assert!(run.stdout.contains("collected"), "{}", run.stdout);
}
