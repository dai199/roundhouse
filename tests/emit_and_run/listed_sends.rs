//! #143: a `send` whose name a frozen constant list spells becomes a `case` over those names, on any receiver; one
//! the list does not decide stays the send, and either answers as Ruby's does.

use super::emit_and_run;
use super::listed_sends_app::{app, SCRIPT};
use roundhouse::project::BuildTarget;

#[test]
fn a_name_a_constant_list_spells_is_a_case() {
    let (emitted, errors) = app().emit(BuildTarget::Ruby);
    assert!(errors.is_empty(), "{errors:#?}");
    let panel = std::fs::read_to_string(emitted.join("app/models/panel.rb")).expect("emitted panel");
    assert!(!panel.contains("send(\"#{") && !panel.contains("send(k)"), "a computed send is left:\n{panel}");
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("listed sends passed"), "{}", run.stdout);
}

/// `send` takes a String as it does a Symbol: a list of both raised for the String.
#[test]
fn a_list_of_a_symbol_and_a_string_sends_both() {
    emit_and_run::real_blog()
        .write(
            "app/lib/mixed.rb",
            "class Mixed\n  def a = 1\n  def b = 2\n  def both = [:a, \"b\"].map { |k| send(k) }\n  def symbols = [:a, \"b\", nil].map { |k| k.is_a?(Symbol) ? send(k) : k }\nend\n",
        )
        .run_ruby("raise Mixed.new.both.inspect unless Mixed.new.both == [1, 2]\nraise \"tested\" unless Mixed.new.symbols == [1, \"b\", nil]\n")
        .assert_passes();
}

/// `public_send` refuses a private method, on `self` too; `send` calls it.
#[test]
fn public_send_of_a_private_method_is_refused() {
    emit_and_run::real_blog()
        .write(
            "app/lib/closed.rb",
            r##"class Closed
  KEYS = %i[left right].freeze
  def listed = KEYS.map { |k| public_send(k) }
  def literal = %i[left right].map { |k| public_send(k) }
  def built = KEYS.map { |k| public_send(:"#{k}") }
  def sent = KEYS.map { |k| send(k) }

  private

  def left = 1
  def right = 2
end
"##,
        )
        .run_ruby(
            r#"closed = Closed.new
refused = [-> { closed.listed }, -> { closed.literal }, -> { closed.built }].map do |call|
  call.call
  false
rescue NoMethodError
  true
end
raise refused.inspect unless refused == [true, true, true]
raise "sent" unless closed.sent == [1, 2]
"#,
        )
        .assert_passes();
}

/// A list that may change proves nothing, and a subclass's own list is not its parent's.
#[test]
fn a_list_that_may_change_stays_a_send() {
    let app = || {
        emit_and_run::real_blog()
            .write("app/lib/grown.rb", "class Grown\n  OPEN = %i[a]\n  def self.grow = OPEN << :b\n  def a = 1\n  def b = 2\n  def all = OPEN.map { |k| send(k) }\nend\n")
            .write("app/lib/wide.rb", "class Wide\n  KEYS = %i[a b].freeze\n  def a = 1\n  def b = 2\n  def all = KEYS.map { |k| send(k) }\nend\n")
            .write("app/lib/narrow.rb", "class Narrow < Wide\n  KEYS = %i[b].freeze\n  def own = KEYS.map { |k| send(k) }\nend\n")
    };
    let (emitted, _) = app().emit(BuildTarget::Ruby);
    for (file, kept) in [("grown.rb", true), ("narrow.rb", false), ("wide.rb", false)] {
        let source = std::fs::read_to_string(emitted.join("app/models").join(file)).expect("emitted class");
        assert_eq!(source.contains("send(k)"), kept, "{file}:\n{source}");
    }
    app()
        .run_ruby("Grown.grow\nraise \"grown\" unless Grown.new.all == [1, 2]\nn = Narrow.new\nraise \"narrow\" unless [n.own, n.all] == [[2], [1, 2]]\n")
        .assert_passes();
}

/// A class's own `send` answers, and a constant's list of both kinds under a class test stays as written.
#[test]
fn a_send_the_app_defines_and_a_tested_list_of_both_kinds_stay_sends() {
    emit_and_run::real_blog()
        .write("app/lib/relay.rb", "class Relay\n  KEYS = %i[left right].freeze\n  def send(name) = \"custom #{name}\"\n  def left = \"L\"\n  def right = \"R\"\n  def all = KEYS.map { |k| send(k) }\nend\n")
        .write("app/lib/both.rb", "class Both\n  KEYS = [:left, \"right\"].freeze\n  def left = 1\n  def right = 2\n  def all = KEYS.map { |k| k.is_a?(String) ? __send__(k) : __send__(k) }\nend\n")
        .run_ruby("raise Relay.new.all.inspect unless Relay.new.all == [\"custom left\", \"custom right\"]\nraise Both.new.all.inspect unless Both.new.all == [1, 2]\n")
        .assert_passes();
}
