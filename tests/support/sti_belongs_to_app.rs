//! A `belongs_to` an STI subclass declares, which was dropped with a warning. The expected values are Rails 8.1.4's.

use super::emit_and_run;

const SCHEMA: &str = r##"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "families", force: :cascade do |t|
    t.string "name"
  end

  create_table "merchants", force: :cascade do |t|
    t.string "type", null: false
    t.string "name"
    t.integer "family_id"
    t.integer "target_id"
  end
end
"##;

const FAMILY: &str = r##"class Family < ApplicationRecord
  has_many :family_merchants
end
"##;

const MERCHANT: &str = r##"class Merchant < ApplicationRecord
  validates :name, presence: true
end
"##;

const FAMILY_MERCHANT: &str = r##"class FamilyMerchant < Merchant
  belongs_to :family
  belongs_to :target, class_name: "Family", optional: true

  validates :name, uniqueness: { scope: :family }

  def label = "#{name} of #{family.name}"
end
"##;

const PROVIDER_MERCHANT: &str = r##"class ProviderMerchant < Merchant
end
"##;

pub const SCRIPT: &str = r##"def same(label, got, want)
  raise "#{label}: #{got.inspect}, not #{want.inspect}" unless got == want
end

def errors_of(record)
  record.valid?
  record.errors.full_messages
end

home = Family.create!(name: "Home")
away = Family.create!(name: "Away")
same "missing", errors_of(FamilyMerchant.new), ["Name can't be blank", "Family must exist"]
same "its type", FamilyMerchant.new.tap(&:valid?).errors.details[:family], [{ error: :blank }]
same "a sibling", errors_of(ProviderMerchant.new(name: "p")), []
shop = FamilyMerchant.create!(name: "Shop", family: home)
same "label", FamilyMerchant.find(shop.id).label, "Shop of Home"
same "from the parent", Merchant.find(shop.id).family, home
same "taken", errors_of(FamilyMerchant.new(name: "Shop", family: home)), ["Name has already been taken"]
same "another family", errors_of(FamilyMerchant.new(name: "Shop", family: away)), []
shop.update!(family: away, target: home)
same "moved", [shop.reload.family_id, shop.target], [away.id, home]
same "no parent", [shop.update(family: nil), shop.errors.full_messages], [false, ["Family must exist"]]
same "joins", FamilyMerchant.joins(:family).where(families: { name: "Away" }).map(&:name), ["Shop"]
same "includes", FamilyMerchant.includes(:family).map { |m| m.family.name }, ["Away"]
same "where", FamilyMerchant.where(family: away).count, 1
same "the other side", away.family_merchants.map(&:name), ["Shop"]
puts "merchants passed"
"##;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::Base\nend\n")
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
        .write("db/schema.rb", SCHEMA)
        .write("app/models/family.rb", FAMILY)
        .write("app/models/merchant.rb", MERCHANT)
        .write("app/models/family_merchant.rb", FAMILY_MERCHANT)
        .write("app/models/provider_merchant.rb", PROVIDER_MERCHANT)
}
