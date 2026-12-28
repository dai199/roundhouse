class CUrlValidator < ActiveModel::EachValidator
  SCHEMES = %w[http https].freeze

  def initialize(options)
    super({ schemes: SCHEMES }.merge(options))
  end

  def validate_each(record, attribute, value)
    scheme = value.to_s.split("://").first
    record.errors.add(attribute, :invalid) unless options[:schemes].include?(scheme)
  end
end
