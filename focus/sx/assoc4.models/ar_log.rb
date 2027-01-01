class ArLog < ApplicationRecord
  belongs_to :subject, polymorphic: true, optional: true
end
