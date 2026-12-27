class AxDto
  include ActiveModel::Model
  include ActiveModel::Attributes
  include ActiveModel::Serializers::JSON
  attribute :title, :string
  attribute :count, :integer, default: 2
  attribute :on, :boolean
  attribute :day, :date
  attribute :ratio, :float
  attribute :at, :datetime
  validates :title, presence: true
  validates :count, comparison: { greater_than: 1 }

  def loud = title.to_s.upcase
end
