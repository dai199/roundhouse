ActiveRecord::Schema.define do
  create_table "ax_users", force: :cascade do |t|
    t.string "name"
    t.string "email"
    t.string "password_digest"
    t.string "auth_token"
    t.string "api_key"
    t.integer "age"
    t.string "kind"
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
  end
end
