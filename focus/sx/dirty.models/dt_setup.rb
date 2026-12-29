class DtSetup
  def self.run
    DtItem.delete_all
    DtBox.delete_all
    old = Time.utc(2026, 1, 2, 3, 4, 5)
    DtBox.create!(id: 1, title: "A", created_at: old, updated_at: old)
    DtBox.create!(id: 2, title: "B", created_at: old, updated_at: old)
    DtItem.create!(id: 1, name: "a", qty: 1, dt_box_id: 1, created_at: old, updated_at: old)
    DtItem.create!(id: 2, name: "b", qty: 2, status: :live, kind: :big, dt_box_id: 1, created_at: old, updated_at: old)
    DtItem.create!(id: 3, name: "c", qty: 3, status: :gone, created_at: old, updated_at: old)
    DtBox.where(id: 1).update_all(updated_at: old)
    true
  end
end
