//! A gem compiled from source that holds a `Kernel#binding` (#2916): `gizmo` keeps one in a lambda no code calls, as
//! rack's `BUILDER_TOPLEVEL_BINDING` does.

use super::emit_and_run;

const GEM: &str = "vendor/bundle/ruby/3.4.0/gems/gizmo-0.1.0";

pub const REPORT: &str = r##"module WidgetReport
  def self.line = "gizmo #{Gizmo.version}"
  def self.local(count:) = binding.local_variable_get(:count)
  def self.load(script)
    Gizmo::Builder.load(script)
  rescue NotImplementedError => e
    e.message
  end
end
"##;

pub const SCRIPT: &str = "puts WidgetReport.line\nputs WidgetReport.local(count: 3)\nputs WidgetReport.load(\"1\")\n";

pub const MESSAGE: &str = "`binding` is not supported on Spinel (gizmo-0.1.0/lib/gizmo/builder.rb:1)";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("Gemfile", "source \"https://rubygems.org\"\ngem \"gizmo\"\n")
        .write("Gemfile.lock", "GEM\n  remote: https://rubygems.org/\n  specs:\n    gizmo (0.1.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  gizmo\n")
        .write(".bundle/config", "---\nBUNDLE_PATH: \"vendor/bundle\"\n")
        .write("roundhouse.yml", "extensions:\n  - config/roundhouse\n")
        .write("config/roundhouse/gems.yml", "source_gems:\n  - {gem: \"gizmo\"}\n")
        .write("config/application.rb", "Bundler.require(*Rails.groups)\n")
        .write(&format!("{GEM}/gizmo.gemspec"), "Gem::Specification.new do |s|\n  s.name = \"gizmo\"\n  s.version = \"0.1.0\"\n  s.summary = \"x\"\n  s.authors = [\"roundhouse\"]\n  s.files = Dir[\"lib/**/*.rb\"]\nend\n")
        .write(&format!("{GEM}/lib/gizmo.rb"), "module Gizmo\n  autoload :Builder, \"gizmo/builder\"\n\n  def self.version = \"0.1.0\"\nend\n")
        .write(&format!("{GEM}/lib/gizmo/builder.rb"), "Gizmo::TOPLEVEL_BINDING = ->(builder) { builder.instance_eval { binding } }\n\nmodule Gizmo\n  class Builder\n    def self.load(script)\n      TOPLEVEL_BINDING.call(new).local_variables.size + script.size\n    end\n  end\nend\n")
        .write("app/models/widget_report.rb", REPORT)
}
