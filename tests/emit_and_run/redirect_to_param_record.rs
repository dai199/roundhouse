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
