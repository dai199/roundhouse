//! `count(column)` counts that column as Rails' SQL does (`COUNT(col)`, `COUNT(distinct col)`), on a model, a relation
//! and an association. lobsters' `Domain#n_submitters` is `stories.count("distinct user_id")`: the association's
//! loaded Array took it as `Array#count(obj)` and answered 0. Shared by `emit_and_run::count_column` (ruby) and
//! `spinel_toolchain::count_column` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/models/count_column_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "app/models/article.rb",
            "  has_many :comments, dependent: :destroy\n",
            "  has_many :comments, dependent: :destroy\n\n  def n_commenters\n    comments.count(\"distinct commenter\")\n  end\n\n  def n_named\n    comments.count(:commenter)\n  end\n\n  def n_matching(body)\n    Comment.where(article_id: id, body: body).count(\"distinct commenter\")\n  end\n\n  def self.n_commenters_everywhere\n    Comment.count(\"distinct commenter\")\n  end\n",
        )
        .write(
            TEST,
            r#"require "test_helper"

class CountColumnTest < ActiveSupport::TestCase
  test "count with a column counts it in SQL" do
    Comment.delete_all
    article = Article.create!(title: "Counts", body: "Body long enough.")
    other = Article.create!(title: "Others", body: "Body long enough.")
    article.comments.create!(commenter: "bea", body: "one")
    article.comments.create!(commenter: "bea", body: "two")
    article.comments.create!(commenter: "cal", body: "two")
    other.comments.create!(commenter: "dee", body: "two")
    assert_equal 2, article.n_commenters
    assert_equal 3, article.n_named
    assert_equal 2, article.n_matching("two")
    assert_equal 3, Article.n_commenters_everywhere
    assert_equal 3, article.comments.count
  end
end
"#,
        )
}
