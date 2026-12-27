class AsPlayer < ApplicationRecord
  belongs_to :as_team, optional: true, counter_cache: true
  has_one :as_badge, dependent: :destroy
  has_many :as_taggings, as: :taggable
  delegate :name, to: :as_team, prefix: :team, allow_nil: true
  validates :name, presence: true
  accepts_nested_attributes_for :as_badge, update_only: true
end
