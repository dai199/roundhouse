class Person
  include ActiveModel::Model
  include ActiveModel::Attributes
  include ActiveModel::Validations::Callbacks

  attribute :name, :string
  attribute :age, :integer
  attribute :email, :string
  attribute :score, :float, default: 1.5
  attribute :admin, :boolean, default: false
  attribute :born_on, :date
  attribute :role, :string, default: -> { "guest" }

  before_validation { self.name = name.strip if name }

  validates :name, presence: true, length: { minimum: 2, maximum: 10 }
  validates :age, numericality: { only_integer: true, greater_than: 0, less_than_or_equal_to: 150 }, allow_nil: true
  validates :email, format: { with: /\A[^@]+@[^@]+\z/, message: "is not an address" }, allow_blank: true
  validates :role, inclusion: { in: %w[guest member], message: "%{value} is no role" }
  validate :no_bad_name

  def no_bad_name
    errors.add(:base, "Bad person") if name == "bad"
    errors.add(:name, :taken) if name == "taken"
    errors.add(:name, :custom, message: "is odd", hint: 1) if name == "odd"
  end
end
