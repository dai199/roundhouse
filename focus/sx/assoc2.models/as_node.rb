class AsNode < ApplicationRecord
  belongs_to :parent, class_name: "AsNode", optional: true
  has_many :children, class_name: "AsNode", foreign_key: :parent_id, inverse_of: :parent, dependent: :destroy
end
