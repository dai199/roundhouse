class ArLine < ApplicationRecord
  belongs_to :ar_post
  after_destroy { ArLog.create!(name: "gone #{name}") }
end
