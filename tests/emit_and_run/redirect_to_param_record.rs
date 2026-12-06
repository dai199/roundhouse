//! `redirect_to @article` is Rails' `article_url(@article)`, whose `:id`
//! is `@article.to_param`. The polymorphic rewrite projected the record
//! to `@article.id`, so a model with its own `to_param` redirected to
//! the bare id, and `article_path(@article)` written in a controller did
//! the same.

use super::emit_and_run;

fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "app/models/article.rb",
            "  validates :title, presence: true\n",
            "  validates :title, presence: true\n\n  def to_param\n    \"#{id}-post\"\n  end\n",
        )
        .edit("app/controllers/articles_controller.rb", "only: %i[ show edit update destroy ]", "only: %i[ show edit update destroy back ]")
        .edit(
            "app/controllers/articles_controller.rb",
            "  def edit\n  end\n",
            "  def edit\n  end\n\n  def back\n    redirect_to article_path(@article)\n  end\n",
        )
        .edit("config/routes.rb", "  root \"articles#index\"\n", "  root \"articles#index\"\n  get \"/back/:id\" => \"articles#back\"\n")
}

#[test]
fn a_redirect_to_a_record_fills_its_segment_with_to_param() {
    app()
        .run_ruby(
            r##"ActionController::Base.allow_forgery_protection = false
def request(method, path, body = "")
  Main.run_rack(
    "REQUEST_METHOD" => method, "PATH_INFO" => path, "QUERY_STRING" => "",
    "CONTENT_TYPE" => "application/x-www-form-urlencoded", "CONTENT_LENGTH" => body.bytesize.to_s,
    "HTTP_ACCEPT" => "text/html", "rack.input" => StringIO.new(body)
  )
end
def location(response)
  response[1].find { |k, _| k.downcase == "location" }&.last.to_s
end
created = request("POST", "/articles", "article%5Btitle%5D=First&article%5Bbody%5D=A+body+long+enough+to+save.")
article = Article.last
raise "create: #{created[0]} #{location(created)}" unless location(created).end_with?("/articles/#{article.id}-post")
updated = request("PATCH", "/articles/#{article.to_param}", "article%5Btitle%5D=Second")
raise "update: #{updated[0]} #{location(updated)}" unless location(updated).end_with?("/articles/#{article.id}-post")
back = request("GET", "/back/#{article.id}")
raise "back: #{back[0]} #{location(back)}" unless location(back).end_with?("/articles/#{article.id}-post")
puts "redirect to_param passed"
"##,
        )
        .assert_passes();
}

const SLUG_TEST: &str = r#"require "test_helper"

class SlugsControllerTest < ActionDispatch::IntegrationTest
  test "a record's route helper takes its to_param" do
    article = Article.create!(title: "Slugged", body: "A body long enough to save.")
    assert_equal "/articles/#{article.id}-post", article_path(article)
    post articles_url, params: { article: { title: "Next", body: "Another body long enough." } }
    assert_redirected_to article_url(Article.last)
  end
end
"#;

/// A test body's route helper takes a record's `to_param` as the controller's redirect does: the test projection
/// read `id`, so `article_path(article)` was `/articles/1`, and the stock controller tests' `assert_redirected_to
/// article_url(@article)` would expect the bare id the controller no longer redirects to.
#[test]
fn a_test_body_route_helper_takes_to_param() {
    app()
        .write("test/controllers/slugs_controller_test.rb", SLUG_TEST)
        .run_tests(&[
            "test/controllers/slugs_controller_test.rb",
            "test/controllers/articles_controller_test.rb",
            "test/controllers/comments_controller_test.rb",
        ])
        .assert_passes();
}

const ELSEWHERE_TEST: &str = r#"require "test_helper"

class ElsewhereControllerTest < ActionDispatch::IntegrationTest
  test "a namespaced redirect takes the record's to_param" do
    article = Article.create!(title: "Slugged", body: "A body long enough to save.")
    patch admin_article_url(article)
    assert_redirected_to "http://www.example.com/admin/articles/#{article.id}-post"
    assert_redirected_to admin_article_url(article)
  end

  test "a polymorphic redirect through another controller's as: route takes the record's to_param" do
    article = Article.create!(title: "Slugged", body: "A body long enough to save.")
    comment = article.comments.create!(commenter: "c", body: "A comment.")
    get "/notes/#{comment.id}/jump"
    assert_redirected_to "http://www.example.com/notes/#{comment.id}-note"
    assert_redirected_to comment_url(comment)
  end
end
"#;

/// A helper whose controller does not name its model (`namespace :admin`, or `as: :comment` on `PagesController`)
/// still fills `:id` from the record's `to_param`: the segment table read the model off the controller alone, so
/// `admin_article_url(@article)` and `redirect_to @comment` kept the bare id while a test's `comment_url(comment)`
/// took the `to_param`.
#[test]
fn a_helper_on_another_controller_takes_to_param() {
    app()
        .edit(
            "app/models/comment.rb",
            "  validates :body, presence: true\n",
            "  validates :body, presence: true\n\n  def to_param\n    \"#{id}-note\"\n  end\n",
        )
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  namespace :admin do\n    resources :articles, only: [:show, :update]\n  end\n  get \"/notes/:id\" => \"pages#comment\", as: :comment\n  get \"/notes/:id/jump\" => \"pages#jump\"\n",
        )
        .write(
            "app/controllers/admin/articles_controller.rb",
            "class Admin::ArticlesController < ApplicationController\n  def show\n    @article = Article.find(params.expect(:id))\n    render plain: @article.title\n  end\n\n  def update\n    @article = Article.find(params.expect(:id))\n    redirect_to admin_article_url(@article)\n  end\nend\n",
        )
        .write(
            "app/controllers/pages_controller.rb",
            "class PagesController < ApplicationController\n  def comment\n    @comment = Comment.find(params.expect(:id))\n    render plain: @comment.body\n  end\n\n  def jump\n    @comment = Comment.find(params.expect(:id))\n    redirect_to @comment\n  end\nend\n",
        )
        .write("test/controllers/elsewhere_controller_test.rb", ELSEWHERE_TEST)
        .run_tests(&["test/controllers/elsewhere_controller_test.rb"])
        .assert_passes();
}

/// Every emitted file under `dir` whose path names a test, with its text.
fn test_files(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("readdir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            test_files(&path, out);
        } else if path.to_string_lossy().contains("test") && !path.to_string_lossy().ends_with(".map") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                out.push((path.display().to_string(), text));
            }
        }
    }
}

/// Only the Ruby family's controllers fill a segment with the record's `to_param` (only they get the segment
/// table); a strict target's controller fills it with the id, so its tests must too, or the stock
/// `assert_redirected_to article_url(@article)` expects a URL its controller never redirects to.
#[test]
fn a_strict_targets_tests_fill_the_segment_as_its_controllers_do() {
    for target in [roundhouse::project::BuildTarget::Typescript, roundhouse::project::BuildTarget::Python] {
        let (emitted, errors) = app().emit(target);
        assert!(errors.is_empty(), "{target:?}: {errors:#?}");
        let mut tests = Vec::new();
        test_files(&emitted, &mut tests);
        let helpers: Vec<&(String, String)> = tests.iter().filter(|(_, text)| text.contains("article_path")).collect();
        assert!(!helpers.is_empty(), "{target:?}: no emitted test calls `article_path`");
        for (path, text) in helpers {
            assert!(!text.contains("to_param"), "{target:?}: {path} sends `to_param` where its controller sends `id`:\n{text}");
        }
    }
}

const FEATURED_TEST: &str = r#"require "test_helper"

class FeaturedControllerTest < ActionDispatch::IntegrationTest
  test "a helper naming no model fills the segment as its controller does" do
    article = Article.create!(title: "Slugged", body: "A body long enough to save.")
    get "/featured/#{article.id}/jump"
    assert_redirected_to featured_url(article)
  end
end
"#;

/// A test's route helper sends a record `to_param` only where the segment table does, the table its controller reads:
/// a helper whose route names no model (`as: :featured` on `PagesController`) keeps an id-shaped segment, so the
/// controller redirects to the id, and the test, which typed the record and sent it `to_param`, expected another URL.
/// Both take the id there, as upstream did; Rails would take `to_param`, a gap of the table's lookup.
#[test]
fn a_test_fills_a_segment_its_controller_fills_with_the_id() {
    app()
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  get \"/featured/:id\" => \"pages#featured\", as: :featured\n  get \"/featured/:id/jump\" => \"pages#jump\"\n",
        )
        .write(
            "app/controllers/pages_controller.rb",
            "class PagesController < ApplicationController\n  def featured\n    render plain: Article.find(params.expect(:id)).title\n  end\n\n  def jump\n    @article = Article.find(params.expect(:id))\n    redirect_to featured_url(@article)\n  end\nend\n",
        )
        .write("test/controllers/featured_controller_test.rb", FEATURED_TEST)
        .run_tests(&["test/controllers/featured_controller_test.rb"])
        .assert_passes();
}
