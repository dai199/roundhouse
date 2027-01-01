ActiveRecord::Schema.define do
  create_table "authors", force: :cascade do |t|
    t.string "name"
    t.integer "age"
    t.boolean "active", default: true
    t.datetime "created_at"
    t.datetime "updated_at"
  end
  create_table "books", force: :cascade do |t|
    t.integer "author_id"
    t.string "title"
    t.integer "pages", default: 0
    t.decimal "price", precision: 8, scale: 2
    t.integer "status", default: 0
    t.date "out_on"
    t.datetime "created_at"
    t.datetime "updated_at"
  end
  create_table "reviews", force: :cascade do |t|
    t.integer "book_id"
    t.integer "stars"
    t.string "body"
  end
end
