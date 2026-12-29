class ArTopic < ApplicationRecord
  has_many :ar_posts_ar_topics, class_name: "ArTopicPost", foreign_key: :ar_topic_id, dependent: :delete_all
  has_many :ar_posts, through: :ar_posts_ar_topics, source: :ar_post
end
