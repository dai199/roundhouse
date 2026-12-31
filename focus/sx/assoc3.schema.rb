ActiveRecord::Schema.define do
  create_table "ar_posts", force: :cascade do |t|
    t.string "name"
    t.integer "ar_notes_count", default: 0
  end
  create_table "ar_labels", force: :cascade do |t|
    t.string "name"
  end
  create_table "ar_links", force: :cascade do |t|
    t.integer "ar_post_id"
    t.integer "ar_label_id"
  end
  create_table "ar_topics", force: :cascade do |t|
    t.string "name"
  end
  create_table "ar_posts_ar_topics", id: false, force: :cascade do |t|
    t.integer "ar_post_id"
    t.integer "ar_topic_id"
  end
  create_table "ar_notes", force: :cascade do |t|
    t.integer "ar_post_id"
    t.string "name"
  end
  create_table "ar_lines", force: :cascade do |t|
    t.integer "ar_post_id"
    t.string "name"
  end
  create_table "ar_logs", force: :cascade do |t|
    t.integer "subject_id"
    t.string "subject_type"
    t.string "name"
  end
end
