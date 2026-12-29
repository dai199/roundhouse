class AxUser < ApplicationRecord
  has_secure_password
  has_secure_token :auth_token
  has_secure_token :api_key, length: 36
  validates :name, presence: true, length: { maximum: 5 }
  validates :email, uniqueness: true, format: { with: /@/ }, allow_blank: true
  with_options if: -> { kind == "adult" } do
    validates :age, presence: true, numericality: { greater_than: 17 }
    validates :email, presence: true
  end
  validates_with AxNameValidator, word: "bad"
  validates_each :kind, allow_nil: true do |record, attr, value|
    record.errors.add(attr, "is odd") if value == "odd"
  end
end
