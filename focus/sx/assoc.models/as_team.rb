class AsTeam < ApplicationRecord
  has_many :as_players, -> { order(:rank) }, dependent: :nullify
  has_many :as_badges, through: :as_players
  has_many :as_taggings, as: :taggable, dependent: :destroy
  has_many :as_tags, through: :as_taggings
  has_one :captain, -> { where(rank: 1) }, class_name: "AsPlayer"
  accepts_nested_attributes_for :as_players, allow_destroy: true, reject_if: ->(a) { a[:name].blank? }
  validates :name, presence: true
end
