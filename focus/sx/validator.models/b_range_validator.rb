class BRangeValidator < ActiveModel::Validator
  def validate(record)
    return if record.low.nil? || record.high.nil?
    record.errors.add(:base, "low over high") if record.low > record.high
    record.errors.add(:low, :too_low, message: "is under #{options[:floor]}") if options[:floor] && record.low < options[:floor]
  end
end
