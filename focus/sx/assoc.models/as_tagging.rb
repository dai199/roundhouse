class AsTagging < ApplicationRecord
  belongs_to :as_tag
  belongs_to :taggable, polymorphic: true
end
