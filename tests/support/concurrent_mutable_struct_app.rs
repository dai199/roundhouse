//! A gem compiled from source whose settings class subclasses a `Concurrent::MutableStruct.new(…)` constant (#2138).
//! The expected values are concurrent-ruby 1.3.6's on the same classes.

use super::emit_and_run;

const GEM: &str = "vendor/bundle/ruby/3.4.0/gems/shelf-1.0.0";

pub const SCRIPT: &str = "puts ArticleBox.line\nputs ArticleBox.pair\n";

pub const EXPECTED: &str = "3 / plain / set\n3\n";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("Gemfile", "source \"https://rubygems.org\"\ngem \"shelf\"\n")
        .write("Gemfile.lock", "GEM\n  remote: https://rubygems.org/\n  specs:\n    concurrent-ruby (1.3.6)\n    shelf (1.0.0)\n      concurrent-ruby\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  shelf\n")
        .write(".bundle/config", "---\nBUNDLE_PATH: \"vendor/bundle\"\n")
        .write("roundhouse.yml", "extensions:\n  - config/roundhouse\n")
        .write("config/roundhouse/gems.yml", "source_gems:\n  - {gem: \"shelf\"}\n")
        .write("config/application.rb", "Bundler.require(*Rails.groups)\n")
        .write(&format!("{GEM}/shelf.gemspec"), "Gem::Specification.new do |s|\n  s.name = \"shelf\"\n  s.version = \"1.0.0\"\n  s.summary = \"x\"\n  s.authors = [\"roundhouse\"]\n  s.files = Dir[\"lib/**/*.rb\"]\n  s.add_dependency \"concurrent-ruby\"\nend\n")
        .write(&format!("{GEM}/lib/shelf.rb"), "require \"concurrent\"\nrequire \"shelf/config\"\n\nmodule Shelf\nend\n")
        .write(&format!("{GEM}/lib/shelf/config.rb"), "module Shelf\n  Settings = Concurrent::MutableStruct.new(:size, :label)\n\n  class Config < Settings\n    def self.default\n      new(3, nil)\n    end\n\n    def label\n      super || \"plain\"\n    end\n  end\nend\n")
        .write("app/models/point_pair.rb", "class PointPair < Concurrent::MutableStruct.new(:x, :y)\n  def initialize(x, y = 2)\n    super\n  end\n\n  def sum = x + y\nend\n")
        .write("app/models/article_box.rb", "class ArticleBox\n  def self.line\n    config = Shelf::Config.default\n    was = config.label\n    config.label = \"set\"\n    [config.size, was, config.label].join(\" / \")\n  end\n\n  def self.pair = PointPair.new(1).sum\nend\n")
}
