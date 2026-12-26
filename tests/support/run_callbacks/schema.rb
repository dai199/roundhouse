ActiveRecord::Schema.define(version: 1) do
  create_table "items", force: :cascade do |t|
    t.string "name"
    t.integer "n"
  end
end
