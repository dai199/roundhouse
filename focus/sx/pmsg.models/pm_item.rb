class PmItem < ApplicationRecord
  TEXT = "needs a kind"
  validates :name, presence: { message: "is needed" }
  validates :kind, presence: { message: TEXT }
  validates :code, presence: { message: :required }
  validates :note, presence: { message: ->(record, data) { "wants #{data[:attribute]}" } }
  validates :memo, presence: { message: proc { "memo please" } }
  validates :extra, presence: { message: I18n.t("errors.messages.blank") }
end
