use super::{emit_and_run, string_remove};

#[test]
fn string_remove_takes_a_regexp_in_emitted_ruby() {
    let run = emit_and_run::real_blog()
        .write("app/models/string_remove_probe.rb", string_remove::SOURCE)
        .run_ruby(string_remove::ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("String remove emitted contract passed"));
}
