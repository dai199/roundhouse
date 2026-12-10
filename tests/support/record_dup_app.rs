//! `record.dup` is Rails' (`Core#initialize_dup`, `Timestamp#initialize_dup`): a new record with no primary key,
//! timestamps or associations, its attributes pending, whose save inserts a row of its own. Ruby's own `dup` kept the
//! id and persisted flag, so saving the copy rewrote the original's row, and the copy shared the original's held
//! associations. The expected values are ActiveRecord 8.1.4.1's. Shared by `emit_and_run::record_dup` (ruby) and the
//! Spinel lane.

use super::emit_and_run;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog().edit(
        "app/models/article.rb",
        "  validates :title, presence: true\n",
        "  validates :title, presence: true\n\n  def self.dup_probe\n    a = Article.create!(title: \"Title\", body: \"Body long enough for validation.\")\n    a.comments.create!(commenter: \"x\", body: \"y\")\n    d = a.dup\n    first = [d.id, d.new_record?, d.persisted?, d.title, d.created_at, d.updated_at, d.comments.size, d.changed.sort]\n    d.save!\n    second = [d.id == a.id, Article.count, a.reload.title]\n    f = Article.new(title: \"Fresh\", body: \"Body long enough for validation.\")\n    f.comments << Comment.new(commenter: \"ann\", body: \"one\")\n    c = f.dup\n    c.comments << Comment.new(commenter: \"cal\", body: \"two\")\n    [first, second, [f.comments.size, c.comments.size]]\n  end\n",
    )
}

pub const SCRIPT: &str = r#"Article.delete_all
got = Article.dup_probe
want = [[nil, true, false, "Title", nil, nil, 0, ["body", "title"]], [false, 2, "Title"], [1, 1]]
raise "got #{got.inspect}" unless got == want
puts "dup passed"
"#;
