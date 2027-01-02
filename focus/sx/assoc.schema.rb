ActiveRecord::Schema.define do
  create_table "as_teams", force: :cascade do |t|
    t.string "name"
    t.integer "as_players_count", default: 0
  end
  create_table "as_players", force: :cascade do |t|
    t.integer "as_team_id"
    t.string "name"
    t.integer "rank"
    t.datetime "updated_at"
  end
  create_table "as_badges", force: :cascade do |t|
    t.integer "as_player_id"
    t.string "code"
  end
  create_table "as_tags", force: :cascade do |t|
    t.string "label"
  end
  create_table "as_taggings", force: :cascade do |t|
    t.integer "as_tag_id"
    t.string "taggable_type"
    t.integer "taggable_id"
  end
  create_table "as_nodes", force: :cascade do |t|
    t.integer "parent_id"
    t.string "name"
  end
end
