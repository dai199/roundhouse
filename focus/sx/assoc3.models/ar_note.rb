class ArNote < ApplicationRecord
  belongs_to :ar_post, optional: true, counter_cache: true
end
