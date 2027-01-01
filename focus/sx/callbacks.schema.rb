ActiveRecord::Schema.define do
  create_table "cb_posts", force: :cascade do |t|
    t.string "title"
    t.string "slug"
    t.integer "cb_notes_count", default: 0
    t.datetime "created_at"
    t.datetime "updated_at"
  end
  create_table "cb_notes", force: :cascade do |t|
    t.integer "cb_post_id"
    t.string "body"
  end
end
