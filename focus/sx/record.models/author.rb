class Author < ApplicationRecord
  has_many :books, dependent: :destroy
  has_many :reviews, through: :books
  validates :name, presence: true
  scope :active, -> { where(active: true) }
  scope :older, ->(n) { where("age > ?", n) }
end
