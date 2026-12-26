class DtItem < ApplicationRecord
  belongs_to :dt_box, optional: true, touch: true
  enum :status, { draft: 0, live: 1, gone: 2 }
  enum :kind, { big: "b", small: "s" }, prefix: true
  store :settings, accessors: [:color, :size], coder: JSON
  attribute :note, :string, default: "n"
  attribute :level, :integer
  scope :named, ->(n) { where(name: n) }
  scope :many, -> { where("qty > 1") }
  validates :name, presence: true
end
