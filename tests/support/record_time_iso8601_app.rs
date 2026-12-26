//! #1671: a record time's `iso8601` in a template. Rails 8.1.4 writes no
//! fraction, and `Z` for UTC; `RENDERS` is its text.

use super::emit_and_run;

pub const RENDERS: &[&str] = &[
    r#"<p id="text">2026-11-01T09:30:15Z</p>"#,
    r#"<p id="builder"><time datetime="2026-11-01T09:30:15Z">Posted</time></p>"#,
    r#"<p id="time_tag"><time datetime="2026-11-01T09:30:15Z">Posted</time></p>"#,
    r#"<p id="helper">at 2026-11-01T09:30:15Z</p>"#,
];

/// real-blog's show page, with the articles' `created_at` fixed.
pub fn app() -> emit_and_run::Overlay {
    let asserts: String = RENDERS.iter().map(|r| format!("    assert_includes response.body, \"{}\"\n", r.replace('"', "\\\""))).collect();
    emit_and_run::real_blog()
        .write("app/helpers/posted_helper.rb", "module PostedHelper\n  def posted(article)\n    \"at #{article.created_at.iso8601}\"\n  end\nend\n")
        .edit(
            "app/views/articles/show.html.erb",
            "  <h1 class=\"font-bold text-4xl\"><%= @article.title %></h1>\n",
            concat!(
                "  <h1 class=\"font-bold text-4xl\"><%= @article.title %></h1>\n",
                "<p id=\"text\"><%= @article.created_at.iso8601 %></p>\n",
                "<p id=\"builder\"><%= tag.time \"Posted\", datetime: @article.created_at.iso8601 %></p>\n",
                "<p id=\"time_tag\"><%= time_tag @article.created_at, \"Posted\" %></p>\n",
                "<p id=\"helper\"><%= posted(@article) %></p>\n",
            ),
        )
        .edit("test/fixtures/articles.yml", "  title: Getting Started with Rails\n", "  title: Getting Started with Rails\n  created_at: 2026-11-01 09:30:15.5\n")
        .write(
            "test/controllers/articles_controller_test.rb",
            &format!(
                "require \"test_helper\"\n\nclass ArticlesControllerTest < ActionDispatch::IntegrationTest\n  setup do\n    @article = articles(:one)\n  end\n\n  test \"content tag renders\" do\n    get article_url(@article)\n    assert_response :success\n{asserts}  end\nend\n"
            ),
        )
}
