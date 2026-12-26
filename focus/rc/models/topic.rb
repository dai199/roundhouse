class Topic
  include ActiveModel::Model
  include ActiveModel::Validations::Callbacks
  attr_accessor :title, :author_name, :content, :approved, :created_at, :price, :after_validation_performed

  after_validation :perform_after_validation

  def condition_is_true = true
  def condition_is_false = false

  def perform_after_validation
    self.after_validation_performed = true
  end

  def my_validation
    errors.add :title, "is missing" unless title
  end

  def my_validation_with_arg(attr)
    errors.add attr, "is missing" unless public_send(attr)
  end

  def five = 5
  def raw_price = price
end
