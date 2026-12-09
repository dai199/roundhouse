//! A record given to a `?` placeholder binds as its id, as Rails' `quote_bound_value` reads `id_for_database`
//! (lobsters' `Moderation.for_story` passes `story.user` and `story`), in a list for `IN (?)` too, and a model naming
//! another primary key binds that key rather than its table's `id` column. Shared by
//! `emit_and_run::bind_record_id` (ruby) and `spinel_toolchain::bind_record_id` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/models/bind_record_id_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "db/schema.rb",
            "  create_table \"articles\", force: :cascade do |t|\n",
            "  create_table \"keyed_tokens\", primary_key: \"code\", id: :string, force: :cascade do |t|\n    t.integer \"id\"\n    t.string \"label\"\n  end\n\n  create_table \"articles\", force: :cascade do |t|\n",
        )
        .write("app/models/keyed_token.rb", "class KeyedToken < ApplicationRecord\n  self.primary_key = \"code\"\nend\n")
        .write(
        TEST,
        r#"require "test_helper"

class BindRecordIdTest < ActiveSupport::TestCase
  test "a record binds as its id" do
    a = Article.create!(title: "Bound", body: "A body long enough to pass validation.")
    b = Article.create!(title: "Other", body: "A body long enough to pass validation.")
    assert_equal ["Bound"], Article.where("id = ?", a).map(&:title)
    assert_equal ["Bound", "Other"], Article.where("id IN (?)", [a, b]).order(:id).map(&:title)
    # The primary key, not the table's `id` column, as `id_for_database` reads it.
    k = KeyedToken.create!(code: "abc", id: 17, label: "keyed")
    KeyedToken.create!(code: "17", id: 99, label: "decoy")
    assert_equal ["keyed"], KeyedToken.where("code = ?", k).map(&:label)
  end
end
"#,
    )
}
