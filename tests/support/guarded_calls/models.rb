class User < ApplicationRecord
  include Syncs
  enum :status, { active: "active", inactive: "inactive" }
end
class Item < ApplicationRecord
  include Syncs
  def secret = respond_to?(:hidden) && hidden
  def respond_to_missing?(name, include_all = false) = name == :hidden || super
  private def hidden = "yes"
end
class Post < ApplicationRecord
  include Syncs
  has_many :notes
  has_many :readers, through: :notes, source: :user
  def self.known(post) = [post.note_ids, post.reader_ids, post.note_ids.include?(post.notes.first&.id)]
  def self.asked = [known(Post.create!(title: "n", notes: [Note.new(user: User.create!(name: "r"))])), known(Post.new)]
end
class RankedPost < Post
  def rank_of(name) = "#{name} of #{title}"
end
class Note < ApplicationRecord
  belongs_to :post
  belongs_to :user
end
