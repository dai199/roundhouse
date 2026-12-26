//! #203: a mixin of a module neither the app nor the runtime has. An `include` in a model or a plain class is refused
//! (`tests/unmodeled_included_module.rs`); a controller's, and any class's `extend` or `prepend`, is left out of the
//! emitted class, which nothing reported.

use super::emit_and_run;
use roundhouse::project::BuildTarget;

const ARTICLES: &str = "app/controllers/articles_controller.rb";
const FIRST: &str = "class ArticlesController < ApplicationController\n";
const DIAL: &str = "class Dial\n  extend Vendor::Formatting\n  prepend Vendor::Counting\n\n  def render = \"dial\"\nend\n";

fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(ARTICLES, FIRST, &format!("{FIRST}  include Vendor::Formatting\n"))
        .write("app/lib/dial.rb", DIAL)
}

fn missing(app: emit_and_run::Overlay) -> Vec<String> {
    app.analyze_warnings(BuildTarget::Ruby).into_iter().map(|d| d.message).filter(|m| m.contains("has that module")).collect()
}

#[test]
fn a_mixin_of_a_module_nothing_has_is_reported_and_left_out() {
    let warnings = missing(app());
    for mixin in ["`include Vendor::Formatting` in `ArticlesController`", "`extend Vendor::Formatting` in `Dial`", "`prepend Vendor::Counting` in `Dial`"] {
        assert!(warnings.iter().any(|w| w.starts_with(mixin)), "{mixin}: {warnings:#?}");
    }
    app().run_ruby("raise \"dial\" unless Dial.new.render == \"dial\"\nMain.instantiate_controller(:articles) if Main.respond_to?(:instantiate_controller)\n").assert_passes();
}

/// The app's own module, one a class around it holds, Ruby's and Rails' are all there.
#[test]
fn a_mixin_of_a_module_something_has_is_not_reported() {
    let warnings = missing(
        app()
            .write("app/lib/vendor/formatting.rb", "module Vendor\n  module Formatting\n    def fmt(text) = \"<#{text}>\"\n  end\nend\n")
            .write("app/lib/vendor/counting.rb", "module Vendor\n  module Counting\n    def count = 1\n  end\nend\n")
            .write("app/lib/vendor/gauge.rb", "module Vendor\n  class Gauge\n    extend Formatting\n    extend Forwardable\n    extend ActiveModel::Naming\n  end\nend\n"),
    );
    assert!(warnings.is_empty(), "{warnings:#?}");
}

/// A rooted name is the top level's alone, whichever way it is rooted.
#[test]
fn a_rooted_mixin_is_looked_up_at_the_top_level() {
    let app = || {
        emit_and_run::real_blog()
            .write("app/lib/top_fmt.rb", "module TopFmt\n  def top = \"top\"\nend\n")
            .write("app/lib/meter/near_fmt.rb", "class Meter\n  module NearFmt\n    def near = \"near\"\n  end\nend\n")
            .write("app/lib/meter.rb", "class Meter\n  extend ::TopFmt\n  extend ::NearFmt\nend\n")
            .write("app/lib/scale.rb", "class Scale\n  extend Object::TopFmt\nend\n")
    };
    let warnings = missing(app());
    assert!(matches!(warnings.as_slice(), [w] if w.starts_with("`extend ::NearFmt` in `Meter`")), "{warnings:#?}");
    app().run_ruby("raise \"rooted\" unless [Meter.top, Scale.top] == [\"top\", \"top\"]\n").assert_passes();
}

/// #141: a superclass nothing defines stops the class from loading, so `check` says so.
#[test]
fn a_superclass_nothing_defines_is_an_error() {
    let app = || emit_and_run::real_blog().write("app/components/badge.rb", "class Badge < Vendor::Panel\nend\n");
    let errors = app().check_errors();
    assert!(errors.iter().any(|e| e.contains("`Badge` inherits from `Vendor::Panel`")), "{errors:#?}");
    let defined = app().write("app/lib/vendor/panel.rb", "module Vendor\n  class Panel\n  end\nend\n").check_errors();
    assert!(defined.is_empty(), "{defined:#?}");
    emit_and_run::real_blog()
        .write("app/lib/listener.rb", "require \"socket\"\n\nclass Listener < TCPServer\nend\n")
        .run_ruby("raise unless Listener.superclass == TCPServer\n")
        .assert_passes();
    let own = emit_and_run::real_blog().write("app/lib/badge.rb", "class Badge < Inner\n  class Inner\n  end\nend\n").check_errors();
    assert!(own.iter().any(|e| e.contains("`Badge` inherits from `Inner`")), "{own:#?}");
    let ruby = emit_and_run::real_blog().write("app/lib/odd.rb", "module Odd\n  class Failure < StandardError\n  end\n\n  class Loud < Failure\n  end\n\n  class Log < Logger\n  end\nend\n").check_errors();
    assert!(ruby.is_empty(), "{ruby:#?}");
}
