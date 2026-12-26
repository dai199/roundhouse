class CbPost < ApplicationRecord
  has_many :cb_notes, dependent: :destroy

  validates :title, presence: true, length: { maximum: 20 }
  validates :slug, uniqueness: true, allow_nil: true

  before_validation :strip_title
  after_validation { CbLog.add("after_validation") }
  before_save { CbLog.add("before_save") }
  before_save :halt_on_stop
  before_create { CbLog.add("before_create") }
  after_create { CbLog.add("after_create") }
  before_update { CbLog.add("before_update") }
  after_update { CbLog.add("after_update") }
  after_save { CbLog.add("after_save") }
  after_save :second_after_save
  before_destroy { CbLog.add("before_destroy") }
  after_destroy { CbLog.add("after_destroy") }
  after_commit { CbLog.add("commit") }
  after_create_commit { CbLog.add("create_commit") }
  after_update_commit { CbLog.add("update_commit") }
  after_destroy_commit { CbLog.add("destroy_commit") }
  after_rollback { CbLog.add("rollback") }
  after_initialize { CbLog.add("initialize") }
  after_touch { CbLog.add("touch") }

  private

  def strip_title
    CbLog.add("before_validation")
    self.title = title.strip if title
  end

  def halt_on_stop
    throw :abort if title == "stop"
  end

  def around
    CbLog.add("around_in")
    yield
    CbLog.add("around_out")
  end

  def second_after_save
    CbLog.add("after_save2")
  end
end
