class CbNote < ApplicationRecord
  belongs_to :cb_post, counter_cache: true
  after_create { CbLog.add("note_create") }
  before_destroy { CbLog.add("note_destroy") }
  after_commit { CbLog.add("note_commit") }
end
