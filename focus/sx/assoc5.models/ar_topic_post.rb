class ArTopicPost < ApplicationRecord
  self.table_name = "ar_posts_topics"
  belongs_to :ar_post, optional: true
  belongs_to :ar_topic, optional: true
end
