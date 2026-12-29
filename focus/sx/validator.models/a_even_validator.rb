class AEvenValidator < ActiveModel::EachValidator
  def validate_each(record, attribute, value)
    return if value.to_i.even?
    record.errors.add(attribute, options[:message] || "is not even")
  end
end
