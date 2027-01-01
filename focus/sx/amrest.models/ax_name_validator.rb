class AxNameValidator < ActiveModel::Validator
  def validate(record)
    record.errors.add(:base, "no #{options[:word]} names") if record.name == options[:word]
  end
end
