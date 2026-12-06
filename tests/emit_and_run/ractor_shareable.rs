//! Ruby 4.0's Ractor idioms in an app that never starts a Ractor.
//!
//! `Ractor.make_shareable(value)` freezes `value` and answers it, so it is
//! `value.freeze`: frozen at the top, which is what an emitted Ruby program
//! honors (Ruby freezes deeply; see `docs/data/ruby-and-erb.md`). A model's
//! `NAME = Ractor.make_shareable([...])` folds into the validation reading
//! it as `NAME = [...].freeze` does.
//!
//! `define_method(name, &Ractor.shareable_proc { body })` defines the same
//! method as `define_method(name) { body }`: the method's self is its
//! receiver either way. Any other use of `Ractor` stays reported.

use super::emit_and_run;

const WIDGET: &str = r##"class Widget
  STATUS_ICONS = Ractor.make_shareable({ "draft" => "pencil", "live" => "check" })
  NAMES = Ractor.make_shareable([:a, :b, { c: [:d] }])
  FALLBACK = Ractor.make_shareable(->(r) { r.to_s })

  class_attribute :kinds, default: Ractor.make_shareable(%w[a b c])
  class_attribute :parsers, default: {}
  class_attribute :_callback

  def self.register_parser(key, value)
    self.parsers = Ractor.make_shareable(parsers.merge(key => value))
  end

  def self.on_render(method_or_callable = nil, &block)
    self._callback = Ractor.make_shareable(method_or_callable || block)
  end

  register_parser :json, "j"
  on_render { |w| "rendered #{w.name}" }

  attr_reader :name

  def initialize(name)
    @name = name
  end

  def render = self.class._callback.call(self)
end
"##;

const NOTIFIER: &str = r##"module Notifier
  def self.config=(value)
    @config = Ractor.make_shareable(value)
  end

  def self.config
    @config
  end
end
"##;

const WIDGET_TEST: &str = r##"require "test_helper"

class WidgetTest < ActiveSupport::TestCase
  test "make_shareable answers its value, frozen" do
    assert_equal "pencil", Widget::STATUS_ICONS["draft"]
    assert_equal({ c: [:d] }, Widget::NAMES[2])
    assert_equal "5", Widget::FALLBACK.call(5)
    assert_equal %w[a b c], Widget.kinds
    assert_equal({ json: "j" }, Widget.parsers)
    assert_equal "rendered n", Widget.new("n").render
    Notifier.config = { level: "info" }
    assert_equal({ level: "info" }, Notifier.config)
    frozen = [Widget::STATUS_ICONS, Widget::NAMES, Widget::FALLBACK, Widget.kinds, Widget.parsers, Widget._callback, Notifier.config]
    assert_equal [true] * 7, frozen.map(&:frozen?)
  end

  test "a model's make_shareable list constant folds into its validation" do
    assert_equal false, Article.new(title: "admin", body: "a body long enough").valid?
    assert_equal true, Article.new(title: "news", body: "a body long enough").valid?
  end
end
"##;

fn make_shareable_app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write("app/models/widget.rb", WIDGET)
        .write("app/models/notifier.rb", NOTIFIER)
        .write("test/models/widget_test.rb", WIDGET_TEST)
        .edit(
            "app/models/article.rb",
            "  validates :title, presence: true\n",
            "  RESERVED = Ractor.make_shareable(%w[admin root])\n  validates :title, presence: true, exclusion: { in: RESERVED }\n",
        )
}

/// Ruby has `Ractor`, so a program that kept the call would run there too: the output must not need it.
fn assert_no_ractor(run: &emit_and_run::Run, files: &[&str]) {
    for file in files {
        let emitted = std::fs::read_to_string(run.emitted.join(file)).expect("emitted file");
        assert!(!emitted.contains("Ractor"), "{file} still calls Ractor:\n{emitted}");
    }
}

#[test]
fn ractor_make_shareable_runs_as_freeze() {
    let run = make_shareable_app().run_test("test/models/widget_test.rb");
    run.assert_passes();
    assert_no_ractor(&run, &["app/models/widget.rb", "app/models/notifier.rb", "app/models/article.rb"]);
}

const GADGET: &str = r##"class Gadget
  FLAGS = %i[pinned archived].freeze

  def initialize(name, flags = [])
    @name = name
    @title = nil
    @flags = flags
  end

  [:name, :title].each do |attr|
    ivar = :"@#{attr}"
    define_method(:"#{attr}?", &Ractor.shareable_proc { instance_variable_get(ivar).present? })
  end

  FLAGS.each do |flag|
    define_method(:"#{flag}?", &Ractor.shareable_proc { @flags.include?(flag) })
  end

  def self.shout(key)
    define_method(key, &Ractor.shareable_proc { |suffix = "!"| "#{key.to_s.upcase}#{suffix}" })
  end

  def self.typed(key)
    define_method(key, &Ractor.shareable_proc { |type = Article| type.name })
  end

  def self.forward(key)
    define_method(key, &Ractor.shareable_proc { |*args, **kwargs| [args, kwargs] })
  end

  shout :hello
  typed :kind
  forward :pass
end
"##;

const GADGET_TEST: &str = r##"require "test_helper"

class GadgetTest < ActiveSupport::TestCase
  test "define_method with a shareable_proc defines its block's method" do
    gadget = Gadget.new("n", [:pinned])
    assert_equal [true, false], [gadget.name?, gadget.title?]
    assert_equal [true, false], [gadget.pinned?, gadget.archived?]
    assert_equal ["HELLO!", "HELLO?"], [gadget.hello, gadget.hello("?")]
    assert_equal ["Article", "String"], [gadget.kind, gadget.kind(String)]
    assert_equal [[1, 2], { a: 3 }], gadget.pass(1, 2, a: 3)
  end

  test "a shareable_proc's super reaches the method it overrides" do
    assert_equal "padded", Article.new(title: "  padded  ").title
  end
end
"##;

fn define_method_app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write("app/models/gadget.rb", GADGET)
        .write("test/models/gadget_test.rb", GADGET_TEST)
        .edit(
            "app/models/article.rb",
            "  validates :title, presence: true\n",
            "  %i[title].each do |name|\n    define_method(:\"#{name}=\", &Ractor.shareable_proc { |value| super(value.to_s.strip) })\n  end\n\n  validates :title, presence: true\n",
        )
}

#[test]
fn define_method_with_a_shareable_proc_runs() {
    let run = define_method_app().run_test("test/models/gadget_test.rb");
    run.assert_passes();
    assert_no_ractor(&run, &["app/models/gadget.rb", "app/models/article.rb"]);
    // The loop over `FLAGS` unrolls into `def`s, as it does without the wrapper.
    let gadget = std::fs::read_to_string(run.emitted.join("app/models/gadget.rb")).expect("emitted model");
    assert!(gadget.contains("def pinned?"), "{gadget}");
}

#[test]
fn other_ractor_uses_stay_reported() {
    let errors = emit_and_run::real_blog()
        .write(
            "app/models/worker.rb",
            r#"class Worker
  def self.job = Ractor.shareable_proc { 1 }
  def self.spawn = Ractor.new { 1 }
  def self.doubled(list) = list.map(&Ractor.shareable_proc { |x| x * 2 })
  def self.copied(value) = Ractor.make_shareable(value, copy: true)
end
"#,
        )
        .check_errors();
    let ractor: Vec<_> = errors.iter().filter(|e| e.contains("constant not supported (all targets): Ractor")).collect();
    assert_eq!(ractor.len(), 4, "{errors:#?}");
}
