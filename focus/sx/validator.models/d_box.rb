class DBox
  include ActiveModel::Model
  attr_accessor :size, :low, :high, :link, :ftp, :kind, :tag, :nick

  validates :size, a_even: true, allow_nil: true
  validates :size, a_even: { message: "must be even" }, if: -> { kind == "strict" }
  validates_with BRangeValidator, floor: 1
  validates :link, c_url: true, allow_blank: true
  validates :ftp, c_url: { schemes: %w[ftp] }, allow_blank: true
  validates_each :tag, :nick, allow_blank: true do |record, attr, value|
    record.errors.add(attr, "starts with x") if value.start_with?("x")
  end
  validates :kind, inclusion: { in: :kinds }, allow_nil: true
  validate -> { errors.add(:base, "no nick") if nick == "none" }

  def kinds = %w[strict loose]
end
