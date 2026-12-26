//! `Rails.autoloaders.main.push_dir(dir, namespace: X)` and `ignore(dir)` in an initializer (#2643). See
//! `tests/support/autoload_setup_app.rs`.

use super::autoload_setup_app::{ASSERTIONS, INITIALIZER, app};
use super::emit_and_run::{self, Overlay};

const MODULES: &str = "module Billing; end\nmodule Reports; end\n";
const PUSHES: &str = "Rails.autoloaders.main.push_dir(Rails.root.join(\"app\", \"billing\"), namespace: Billing)\nRails.autoloaders.main.push_dir(\"#{Rails.root}/app/reports\", namespace: Reports)\n";

#[test]
fn a_directory_pushed_under_a_namespace_in_a_loop_is_named_under_it() {
    app(INITIALIZER).run_ruby(ASSERTIONS).assert_passes();
}

/// The same setting built from a hash, from strings, and through locals and a constant.
#[test]
fn a_pushed_directory_is_read_however_literals_build_it() {
    for pushes in [
        "{ \"billing\" => Billing, :reports => Reports }.each do |dir, namespace|\n  path = Rails.root.join(\"app\", dir.to_s)\n  Rails.autoloaders.main.push_dir(path, namespace: namespace)\nend\n",
        "%w[billing reports].each { |name| Rails.autoloaders.main.push_dir(Rails.root.join(\"app\", name), namespace: name.camelize.constantize) }\n",
        "NAMESPACES = [Billing, Reports].freeze\nloader = Rails.autoloaders.main\nroot = Rails.root / \"app\"\nNAMESPACES.each { |namespace| loader.push_dir(root.join(namespace.to_s.downcase), namespace: namespace) }\n",
    ] {
        app(&format!("Rails.autoloaders.main.ignore(\"lib/rubocop\")\n{MODULES}{pushes}")).run_ruby(ASSERTIONS).assert_passes();
    }
}

/// A directory no Rails root covers, one with no namespace, the views'
/// folder, and a namespace nested in another. `concerns` stays a root of its own.
#[test]
fn a_pushed_directory_outside_the_apps_own_roots_is_read() {
    emit_and_run::real_blog()
        .write(
            "config/initializers/autoloading.rb",
            "module Views; end\nmodule Outer\n  module Inner; end\nend\nloader = Rails.autoloaders.main\nloader.push_dir(Rails.root.join(\"engines/plain\"))\nloader.push_dir(Rails.root.join(\"engines/inner\"), namespace: Outer::Inner)\nloader.push_dir(Rails.root.join(\"app/views\"), namespace: Views)\nloader.collapse(Rails.root.join(\"engines/inner/parts\"))\n",
        )
        .write("engines/plain/thing.rb", "class Thing\n  def self.answer\n    1\n  end\nend\n")
        .write("engines/inner/parts/widget.rb", "class Outer::Inner::Widget\n  include Payable\n\n  def self.answer\n    2\n  end\nend\n")
        .write("app/inner/concerns/payable.rb", "module Payable\n  def pay\n    4\n  end\nend\n")
        .write("app/views/cards/show.rb", "class Views::Cards::Show\n  def self.answer\n    3\n  end\nend\n")
        .run_ruby("got = [Thing.answer, Outer::Inner::Widget.answer, Views::Cards::Show.answer, Outer::Inner::Widget.new.pay]\nraise got.inspect unless got == [1, 2, 3, 4]\n")
        .assert_passes();
}

/// An ignored file is out of the app, unless something requires it.
#[test]
fn an_ignored_file_is_left_out_unless_it_is_required() {
    let broken = |name: &str| format!("class {name} < NoSuchBase\nend\n");
    emit_and_run::real_blog()
        .write(
            "config/initializers/autoloading.rb",
            "Rails.autoloaders.main.ignore(Rails.root.join(\"app/models/broken.rb\"), \"app/models/*_dev.rb\", [\"lib/tools\"])\nRails.autoloaders.each { |loader| loader.ignore(Rails.root.join(\"app/models/drafts\")) }\nrequire Rails.root.join(\"lib/tools/hammer\")\n",
        )
        .write("app/models/broken.rb", &broken("Broken"))
        .write("app/models/draft_dev.rb", &broken("DraftDev"))
        .write("app/models/drafts/one.rb", &broken("Drafts::One"))
        .write("lib/tools/hammer.rb", "module Tools\n  class Hammer\n    def self.answer\n      6\n    end\n  end\nend\n")
        .write("lib/tools/saw.rb", &broken("Tools::Saw"))
        .run_ruby("got = [Tools::Hammer.answer, defined?(Broken), defined?(DraftDev), defined?(Drafts)]\nraise got.inspect unless got == [6, nil, nil, nil]\n")
        .assert_passes();
}

fn refused(app: Overlay) -> Vec<String> {
    app.ingest_diagnostics()
        .into_iter()
        .filter(|d| d.severity == roundhouse::diagnostic::Severity::Error)
        .map(|d| {
            assert!(!d.span.is_synthetic(), "{d}");
            d.message
        })
        .collect()
}

/// What only the boot decides, or what stops Rails' boot, is an error where it is written.
#[test]
fn a_setting_decided_at_boot_or_that_stops_it_is_refused_where_it_is_written() {
    for (statement, why) in [
        ("Rails.autoloaders.main.push_dir(ENV.fetch(\"DIR\", \"app/billing\"), namespace: Billing)\n", "`push_dir` is read only as"),
        ("if ENV[\"LEAN\"]\n  Rails.autoloaders.main.ignore(Rails.root.join(\"app/billing\"))\nend\n", "`ignore` is read only as"),
        ("Dir[Rails.root.join(\"app/*\")].each { |dir| Rails.autoloaders.main.push_dir(dir, namespace: Billing) }\n", "`push_dir` is read only as"),
        ("dir = \"app/billing\"\ndir = \"app/reports\" if ENV[\"LEAN\"]\nRails.autoloaders.main.ignore(dir)\n", "`ignore` is read only as"),
        ("[Billing].each do |namespace|\n  Rails.autoloaders.main.push_dir(\"app/billing\", namespace: namespace)\n  puts namespace\nend\n", "does something else"),
        ("Rails.autoloaders.main.push_dir(\"app/billing\", namespace: \"Billing\")\n", "takes a class or module"),
        ("Rails.autoloaders.main.push_dir(\"app/missing\", namespace: Billing)\n", "the root directory `app/missing` does not exist"),
        ("Rails.autoloaders.main.push_dir(\"app/billing\", namespace: Ledger)\n", "`Ledger` is defined by no initializer"),
        ("Rails.autoloaders.each { |loader| loader.push_dir(\"app/billing\", namespace: Billing) }\n", "both autoloaders"),
    ] {
        let messages = refused(app(&format!("Rails.autoloaders.main.ignore(\"lib/rubocop\")\n{MODULES}{PUSHES}{statement}")));
        assert_eq!(messages.len(), 1, "{statement}: {messages:#?}");
        assert!(messages[0].contains(why), "{statement}: {messages:#?}");
    }
}

/// Rails' eager load raises Zeitwerk::NameError at such a file.
#[test]
fn a_file_under_a_pushed_namespace_that_defines_another_constant_is_refused() {
    let messages = refused(app(INITIALIZER).write("app/billing/other.rb", "class Other\nend\n"));
    assert_eq!(messages.len(), 1, "{messages:#?}");
    assert!(messages[0].contains("has to define `Billing::Other`, and it defines `Other`"), "{messages:#?}");
}

/// What the initializer says here is not what a first reading of it gives.
#[test]
fn a_setting_whose_value_the_reader_cannot_follow_is_refused() {
    for (statement, why) in [
        ("path = \"lib/a\"\n[\"lib/b\"].each do |other|\n  path = other\n  Rails.autoloaders.main.ignore(path)\nend\nRails.autoloaders.main.ignore(path)\n", "is read only as a statement"),
        ("[\"lib/tools\"].each do |path|\n  result = Registry.register(path)\n  Rails.autoloaders.main.ignore(path)\nend\n", "does something else"),
        ("Rails.autoloaders.main.push_dir(\"app/late\", namespace: Late)\nmodule Late; end\n", "`Late` is defined by no initializer up to this one"),
        ("Late = 1\nRails.autoloaders.main.push_dir(\"app/late\", namespace: Late)\n", "`Late` is defined by no initializer up to this one"),
        ("Rails.autoloaders.main.ignore(\"../../lib\")\n", "takes a path inside the app"),
    ] {
        let messages = refused(app(statement).write("app/late/one.rb", "module Late\n  class One\n  end\nend\n"));
        assert!(messages.iter().any(|m| m.contains(why)), "{statement}: {messages:#?}");
    }
}

/// Zeitwerk's rules for a directory: `__dir__` is the file's own, `ignore` stops at a nested root, `collapse` names one
/// directory, and an ignored file the boot requires is named by nothing.
#[test]
fn a_setting_reaches_the_directories_zeitwerk_gives_it() {
    let nested = "module Billing; end\nRails.autoloaders.main.push_dir(\"app/billing\", namespace: Billing)\nRails.autoloaders.main.collapse(\"app/billing/actions\")\nRails.autoloaders.main.ignore(\"app/billing/custom.rb\")\nRails.autoloaders.main.ignore(\"app/pages\")\nrequire Rails.root.join(\"app/billing/custom\").to_s\n";
    emit_and_run::real_blog()
        .write("config/initializers/loaders/setup.rb", "Rails.autoloaders.main.ignore(File.expand_path(\"../../../lib/tools\", __dir__))\n")
        .write("config/initializers/zeitwerk.rb", nested)
        .write("lib/tools/cop.rb", "class ToolCop < Missing::Base\nend\n")
        .write("app/pages/draft.rb", "class Draft < Missing::Base\nend\n")
        .write("app/pages/concerns/titled.rb", "module Titled\n  def self.word = \"titled\"\nend\n")
        .write("app/billing/custom.rb", "class CustomRate\n  def self.word = \"custom\"\nend\n")
        .write("app/billing/actions/refund.rb", "module Billing\n  class Refund\n    def self.word = \"refund\"\n  end\nend\n")
        .write("app/billing/actions/tax/rate.rb", "module Billing\n  module Tax\n    class Rate\n      def self.word = \"rate\"\n    end\n  end\nend\n")
        .write("app/models/words.rb", "class Words\n  def self.all = [Titled.word, CustomRate.word, Billing::Refund.word, Billing::Tax::Rate.word]\nend\n")
        .run_ruby("raise Words.all.inspect unless Words.all == %w[titled custom refund rate]\n")
        .assert_passes();
}
