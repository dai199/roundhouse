class ArTopic < ApplicationRecord
  has_and_belongs_to_many :ar_posts
end
