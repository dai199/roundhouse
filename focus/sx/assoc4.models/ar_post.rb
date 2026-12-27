class ArPost < ApplicationRecord
  has_many :ar_links
  has_many :ar_labels, through: :ar_links
  has_and_belongs_to_many :ar_topics
  has_many :ar_notes, -> { order(:name) }
  has_many :ar_lines, dependent: :destroy
  has_many :ar_logs, as: :subject
end
