ActiveRecord::Schema.define do
  create_table "dt_items", force: :cascade do |t|
    t.string "name"
    t.integer "status", default: 0, null: false
    t.string "kind"
    t.integer "qty", default: 1
    t.boolean "on", default: false
    t.text "settings"
    t.integer "dt_box_id"
    t.integer "lock_version", default: 0
    t.datetime "done_at"
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
  end
  create_table "dt_boxes", force: :cascade do |t|
    t.string "title"
    t.datetime "seen_at"
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
  end
end
