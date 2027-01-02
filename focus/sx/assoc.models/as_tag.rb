class AsTag < ApplicationRecord
  has_many :as_taggings, dependent: :restrict_with_error
end
