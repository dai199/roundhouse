//! The Ruby half of `support/local_object_defs_app.rs`.

use super::local_object_defs_app::{app, script};

#[test]
fn a_method_of_one_object_answers_as_ruby() {
    let run = app().run_ruby(&script());
    run.assert_passes();
    assert!(run.stdout.contains("object methods passed"), "{}", run.stdout);
}

/// What a lambda beside the object would answer otherwise keeps the report.
#[test]
fn a_method_the_object_may_be_asked_elsewhere_is_reported() {
    for body in [
        // Called through another name, by the program's other code, or by Ruby.
        "left = {}\n    def left.mark = 1\n    other = left\n    other.mark",
        "left = {}\n    def left.mark = 1\n    left.send(:mark)",
        "left = {}\n    def left.to_s = \"mine\"\n    \"#{left}\"",
        "left = {}\n    def left.weigh = 1\n    Scales.of(left)",
        // Not the object the method was defined on.
        "left = {}\n    def left.mark = 1\n    left = {}\n    left.mark",
        "left = {}\n    left.mark if left.any?\n    def left.mark = 1\n    left.mark",
        "left = {}\n    if left.empty?\n      def left.mark = 1\n    end\n    left.mark",
        // The object's own variable.
        "left = {}\n    def left.mark = @mark ||= 1\n    left.mark",
        "left = {}\n    def left.mark = yield\n    left.mark { 1 }",
    ] {
        let (_tree, errors) = app()
            .write("app/models/scales.rb", "class Scales\n  def self.of(thing) = thing.weigh\nend\n")
            .write("app/models/odd.rb", &format!("class Odd\n  def self.asked\n    {body}\n  end\nend\n"))
            .emit(roundhouse::project::BuildTarget::Ruby);
        assert!(errors.iter().any(|e| e.contains("nested def")), "{body}: {errors:#?}");
    }
}
