//! `attribute_present?`, which no emitted model answered. The expected values are Rails 8.1.4's.

use super::emit_and_run;

const SCHEMA: &str = r##"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "labels", force: :cascade do |t|
    t.string "title"
    t.integer "position"
    t.boolean "shown"
    t.json "extra"
    t.datetime "used_at"
  end
end
"##;

const LABEL: &str = r##"class Label < ApplicationRecord
  alias_attribute :heading, :title

  before_validation do
    self.title = title.downcase if attribute_present?("title")
  end

  def self.present(label)
    %w[title position shown extra used_at id heading].select { |name| label.attribute_present?(name) }
  end
end
"##;

pub const SCRIPT: &str = r##"def same(label, got, want)
  raise "#{label}: #{got.inspect}, not #{want.inspect}" unless got == want
end

same "new", Label.present(Label.new), []
same "empty", Label.present(Label.new(title: "", position: 0, shown: false, extra: {})), %w[position shown]
same "blank", Label.present(Label.new(title: " ", extra: [])), %w[title heading]
label = Label.create!(title: "Bug", extra: { "a" => 1 }, used_at: Time.utc(2026, 1, 2))
same "saved", [label.title, Label.present(Label.find(label.id))], ["bug", %w[title extra used_at id heading]]
same "none", Label.create!.title, nil
same "part", Label.select(:id, :position).first.attribute_present?(:title), false
same "a symbol", label.attribute_present?(:title), true
puts "present passed"
"##;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::Base\nend\n")
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
        .write("db/schema.rb", SCHEMA)
        .write("app/models/label.rb", LABEL)
}
