class AxPlain
  include ActiveModel::Serialization
  attr_accessor :name, :size

  def initialize(name, size)
    @name = name
    @size = size
  end

  def attributes = { "name" => nil, "size" => nil }
end
