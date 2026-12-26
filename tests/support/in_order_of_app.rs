//! `in_order_of` on a model and a relation, which neither answered. The expected values are Rails 8.1.4's.

use super::emit_and_run;

const SCHEMA: &str = r##"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "blocks", force: :cascade do |t|
    t.string "domain"
    t.string "language"
    t.integer "severity", default: 0, null: false
    t.integer "weight"
  end
end
"##;

const BLOCK: &str = r##"class Block < ApplicationRecord
  enum :severity, { silence: 0, suspend: 1, noop: 2 }

  scope :by_severity, -> { in_order_of(:severity, %w[noop silence suspend]).order(:domain) }
  scope :localized, ->(locale) { in_order_of(:language, [locale], filter: false).order(:id) }
end
"##;

pub const SCRIPT: &str = r##"def same(label, got, want)
  raise "#{label}: #{got.inspect}, not #{want.inspect}" unless got == want
end

[["a", "en", "suspend", 3], ["b", "ja", "silence", nil], ["c", "en", "noop", 1], ["it's", nil, "noop", 2]].each do |domain, language, severity, weight|
  Block.create!(domain: domain, language: language, severity: severity, weight: weight)
end
ids = Block.order(:id).ids
wanted = [ids[2], ids[0]]
same "on the class", Block.in_order_of(:id, wanted).pluck(:id), wanted
same "with a limit", Block.in_order_of(:id, wanted).limit(1).pluck(:id), [ids[2]]
same "after a condition", Block.where(language: "en").in_order_of(:id, ids.reverse).map(&:domain), %w[c a]
same "an enum's labels", Block.by_severity.map(&:domain), ["c", "it's", "b", "a"]
same "the others last", Block.localized("ja").map(&:domain), ["b", "a", "c", "it's"]
same "a quote", Block.in_order_of(:domain, ["it's", "a"]).pluck(:domain), ["it's", "a"]
same "nil", Block.in_order_of(:weight, [nil, 2, 1]).pluck(:domain), ["b", "it's", "c"]
same "none", Block.in_order_of(:id, []).to_a, []
same "a string name", Block.in_order_of("weight", [3, 1]).count, 2
same "a condition after", Block.in_order_of(:id, wanted).where(domain: "a").pluck(:id), [ids[0]]
puts "order passed"
"##;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::Base\nend\n")
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
        .write("db/schema.rb", SCHEMA)
        .write("app/models/block.rb", BLOCK)
}
