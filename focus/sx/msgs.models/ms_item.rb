class MsItem < ApplicationRecord
  validates :name, length: { maximum: 3, message: "at most %{count}, not %{value}" }, allow_nil: true
  validates :kind, inclusion: { in: %w[a b], message: "%{value} is not a kind" }, allow_nil: true
  validates :size, numericality: { greater_than: 5, message: "over %{count}" }, allow_nil: true
  validates :code, format: { with: /\A\d+\z/, message: "%{attribute} takes digits, %{model}" }, allow_nil: true
end
