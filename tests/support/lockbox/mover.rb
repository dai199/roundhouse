class Mover < ApplicationRecord
  has_encrypted :pin

  # A table that still has the column in the open.
  def self.asked
    mover = create!(name: "m", pin: "1234")
    where(id: mover.id).update_all(pin: "open")
    found = find(mover.id)
    [found.as_json, found.to_json, found.serializable_hash, found.inspect].to_s
  end
end
