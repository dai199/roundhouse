ActiveRecord::Schema.define do
  create_table "pm_items", force: :cascade do |t|
    t.string "name"
    t.string "kind"
    t.string "code"
    t.string "note"
    t.string "memo"
    t.string "extra"
  end
end
