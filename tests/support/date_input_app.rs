//! A date column given what a form may hold. The answers are Rails 8.1.4.1's. Shared with the Spinel lane.

use super::emit_and_run;

pub const TEST: &str = "test/models/visit_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "db/schema.rb",
            "  create_table \"articles\"",
            "  create_table \"visits\", force: :cascade do |t|\n    t.date \"day\"\n  end\n\n  create_table \"articles\"",
        )
        .write("app/models/visit.rb", "class Visit < ApplicationRecord\n  validates :day, presence: true\nend\n")
        .write(
            TEST,
            r#"require "test_helper"

class VisitTest < ActiveSupport::TestCase
  test "a day written another way is read" do
    assert_equal "2026-01-02", Visit.new(day: "2026-1-2").day.to_s
    assert_equal "2026-01-02", Visit.new(day: "Jan 2 2026").day.to_s
    assert_equal "2026-02-01", Visit.new(day: "01/02/2026").day.to_s
    assert_equal "2026-01-02", Visit.new(day: "2026-01-02 10:20").day.to_s
    assert_equal "2026-01-02", Visit.new(day: "2026-01-02").day.to_s
  end

  test "text that is no day is nil, and the validation says so" do
    ["x", " ", "2026-02-30", "2026-13-01", "12:30", "2026-01"].each do |text|
      visit = Visit.new(day: text)
      assert_nil visit.day
      assert_not visit.valid?
    end
  end

  test "an update stores what was read" do
    visit = Visit.create!(day: "2020-01-01")
    visit.update!(day: "2026-1-2")
    assert_equal "2026-01-02", Visit.find(visit.id).day.to_s
    assert_not visit.update(day: "x")
    assert_equal "2026-01-02", Visit.find(visit.id).day.to_s
  end
end
"#,
        )
}
