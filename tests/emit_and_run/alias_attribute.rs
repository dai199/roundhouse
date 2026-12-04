//! `alias_attribute :new, :column`. The expected values are ActiveRecord 8.1.4's answers (sqlite3, the same schema
//! and model).

use roundhouse::project::BuildTarget;

fn widgets(model: &str) -> super::emit_and_run::Overlay {
    super::emit_and_run::empty_app()
        .write(
            "db/schema.rb",
            "ActiveRecord::Schema[8.1].define(version: 1) do\n  create_table \"widgets\", force: :cascade do |t|\n    t.string \"title\"\n    t.string \"encrypted_password\", default: \"\", null: false\n  end\nend\n",
        )
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n")
        .write("app/models/widget.rb", model)
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
}

#[test]
fn an_alias_reads_and_writes_its_column() {
    widgets("class Widget < ApplicationRecord\n  alias_attribute :name, :title\n  validates :name, presence: true\nend\n")
        .run_ruby(
            r##"w = Widget.new(name: "a")
got = [w.name, w.title, w.name?, Widget.new(name: nil).valid?, w.valid?]
raise "new: #{got.inspect}" unless got == ["a", "a", true, false, true]
w.name = "b"
raise "write: #{w.title.inspect}" unless w.title == "b"
w.save!
w.update!(name: "c")
raise "update: #{Widget.find(w.id).title.inspect}" unless Widget.find(w.id).title == "c"
"##,
        )
        .assert_passes();
}

/// The alias names its column in a condition, an order, a pluck and an attribute read, on the model's own implicit
/// receiver, its constant and a chain.
#[test]
fn an_alias_names_its_column_in_a_query() {
    widgets(
        r##"class Widget < ApplicationRecord
  alias_attribute :name, :title

  def self.report
    [where(name: "b").count, find_by(name: "b").title, where.not(name: "b").count,
     order(:name).map(&:title), order(name: :desc).map(&:title), pluck(:name).sort,
     find_by(title: "b").read_attribute(:name), find_by(title: "b")[:name],
     Widget.where(name: "a").order(:name).pluck(:name)]
  end
end
"##,
    )
    .run_ruby(
        r##"Widget.create!(name: "b")
Widget.create!(name: "a")
got = Widget.report
raise "report: #{got.inspect}" unless got == [1, "b", 1, ["a", "b"], ["b", "a"], ["a", "b"], "b", "b", ["a"]]
"##,
    )
    .assert_passes();
}

/// A schema whose digest column predates `has_secure_password`: the alias carries the macro to it, declared in a
/// concern's `included do`.
#[test]
fn has_secure_password_keeps_its_digest_in_the_aliased_column() {
    widgets("class Widget < ApplicationRecord\n  include Authenticatable\nend\n")
        .write(
            "app/models/concerns/authenticatable.rb",
            "module Authenticatable\n  extend ActiveSupport::Concern\n\n  included do\n    alias_attribute :password_digest, :encrypted_password\n    has_secure_password validations: false\n  end\nend\n",
        )
        .run_ruby(
            r##"Widget.create!(title: "b", password: "secret")
r = Widget.find_by(title: "b")
got = [!!r.authenticate("secret"), r.authenticate("nope"), r.password_digest.present?, r.encrypted_password == r.password_digest, Widget.new.password_digest.present?]
raise "auth: #{got.inspect}" unless got == [true, false, true, true, false]
"##,
        )
        .assert_passes();
}

/// An alias named on a receiver whose model isn't known is reported: its column can't be put in its place.
#[test]
fn an_alias_on_an_unknown_receiver_is_an_error() {
    let errors = widgets("class Widget < ApplicationRecord\n  alias_attribute :name, :title\n\n  def self.by(rel)\n    rel.where(name: \"b\")\n  end\nend\n")
        .check_errors();
    assert!(matches!(errors.as_slice(), [e] if e.contains("alias_attribute not supported")), "{errors:#?}");
}

/// The declarations left unexpanded stay errors: an alias of a name that isn't a column, and an alias that is one.
#[test]
fn an_unexpanded_alias_attribute_stays_an_error() {
    for model in [
        "class Widget < ApplicationRecord\n  alias_attribute :name, :nickname\nend\n",
        "class Widget < ApplicationRecord\n  alias_attribute :title, :encrypted_password\nend\n",
    ] {
        let errors = widgets(model).check_errors();
        assert!(errors.iter().any(|e| e.contains("`alias_attribute` in the body of `Widget` is not modelled")), "{model}\n{errors:#?}");
    }
}

/// A target that builds its SQL while lowering names the column too.
#[test]
fn a_compiled_query_names_the_aliased_column() {
    let (tree, errors) = widgets("class Widget < ApplicationRecord\n  alias_attribute :name, :title\n\n  def self.named(n)\n    where(name: n).order(:name).to_a\n  end\nend\n")
        .emit(BuildTarget::Go);
    assert!(errors.is_empty(), "{errors:#?}");
    let model = std::fs::read_dir(tree.join("app/v2"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap_or_default())
        .find(|text| text.contains("func Widget_named"))
        .expect("the widget model");
    let named = &model[model.find("func Widget_named").unwrap()..];
    let named = &named[..named.find("\n}\n").unwrap()];
    assert!(named.contains("title") && !named.contains("\"name\""), "{named}");
}
