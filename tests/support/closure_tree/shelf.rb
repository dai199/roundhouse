class Shelf < ApplicationRecord
  has_closure_tree parent_column_name: "above_id", dependent: :destroy

  def self.asked
    top = create!(label: "top")
    mid = create!(label: "mid", parent: top)
    low = create!(label: "low", parent: mid)
    before = [low.depth, low.above_id == mid.id, low.root.label, mid.leaf?, ShelfHierarchy.count]
    mid.destroy
    [before, ShelfHierarchy.count, pluck(:label)].to_s
  end
end
