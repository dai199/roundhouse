class User < ApplicationRecord
  include Syncs
  enum :status, { active: "active", inactive: "inactive" }
end
class Item < ApplicationRecord
  include Syncs
end
class Post < ApplicationRecord
  include Syncs
end
class RankedPost < Post
  def rank_of(name) = "#{name} of #{title}"
end
