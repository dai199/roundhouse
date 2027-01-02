class Account
  include ActiveModel::Model

  attr_accessor :title, :plan, :password, :password_confirmation, :terms, :count, :limit, :code

  validates :title, presence: { message: "needed" }, on: :create
  validates :plan, exclusion: { in: ["free"] }, if: -> { plan.present? }
  validates :password, confirmation: true, length: { in: 4..8 }, allow_nil: true
  validates :terms, acceptance: true
  validates :count, numericality: { even: true, other_than: 4 }, unless: :no_count?
  validates :limit, comparison: { greater_than: 3 }, allow_nil: true
  validates :code, length: { is: 3 }, absence: false, allow_blank: true
  validates_absence_of :title, on: :archive

  def no_count? = count.nil?
end
