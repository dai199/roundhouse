class Book < ApplicationRecord
  belongs_to :author, optional: true
  has_many :reviews, dependent: :delete_all
  enum :status, { draft: 0, out: 1, gone: 2 }
  scope :long, -> { where(pages: 100..) }
end
