class ArPost < ApplicationRecord
  has_many :ar_links
  has_many :ar_labels, through: :ar_links
  has_many :ar_posts_ar_topics, class_name: "ArPostTopic", foreign_key: :ar_post_id, dependent: :delete_all
  has_many :ar_topics, through: :ar_posts_ar_topics, source: :ar_topic
  has_many :ar_notes, -> { order(:name) }
  has_many :ar_lines, dependent: :destroy
  has_many :ar_logs, as: :subject
end
