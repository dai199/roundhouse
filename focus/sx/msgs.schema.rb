ActiveRecord::Schema.define do
  create_table "ms_items", force: :cascade do |t|
    t.string "name"
    t.string "kind"
    t.integer "size"
    t.string "code"
  end
end
