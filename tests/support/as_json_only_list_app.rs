//! A model's `as_json` that calls `super(only: [...])` with the list written in place, then adds a key, answers
//! `render json:` with that object: Rails keeps the listed names that are attributes, in the list's order, and drops
//! the rest. lobsters' `Tag#as_json` is this shape (with a misspelled `permit_by_new_user`), and `/tags.json` served
//! the HTML page instead. Shared by `emit_and_run::as_json_only_list` (ruby) and `spinel_toolchain::as_json_only_list`.

use super::emit_and_run;

pub const TEST: &str = "test/controllers/article_feeds_controller_test.rb";

const CONTROLLER: &str = "class ArticleFeedsController < ApplicationController\n  def index\n    @articles = Article.order(:id).to_a\n    respond_to do |format|\n      format.html { render plain: \"html\" }\n      format.json { render json: @articles }\n    end\n  end\nend\n";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "app/models/article.rb",
            "  has_many :comments, dependent: :destroy\n",
            "  has_many :comments, dependent: :destroy\n\n  def as_json\n    h = super(only: [:title, :not_a_column, :id])\n    h[:shout] = title.upcase\n    h\n  end\n",
        )
        .edit("config/routes.rb", "  root \"articles#index\"\n", "  root \"articles#index\"\n  get \"/article_feeds\", to: \"article_feeds#index\"\n")
        .write("app/controllers/article_feeds_controller.rb", CONTROLLER)
        .write(
            TEST,
            r#"require "test_helper"

class ArticleFeedsControllerTest < ActionDispatch::IntegrationTest
  test "an as_json listing its only: names in place renders that object" do
    Comment.delete_all
    Article.delete_all
    a = Article.create!(title: "Feeds", body: "Body long enough.")
    get "/article_feeds.json"
    assert_response :success
    assert_equal %([{"title":"Feeds","id":#{a.id},"shout":"FEEDS"}]), response.body
  end
end
"#,
        )
}
