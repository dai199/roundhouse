use super::date_input_app::{TEST, app};
use super::emit_and_run;

#[test]
fn a_date_column_reads_what_a_form_holds() {
    app().run_test(TEST).assert_passes();
}

/// CRuby alone: Spinel's time parsing is built without the Date package, and knows no Date.
#[test]
fn a_datetime_column_takes_a_date_as_its_midnight() {
    const FILE: &str = "test/models/article_test.rb";
    emit_and_run::real_blog()
        .write(
            FILE,
            "require \"test_helper\"\n\nclass ArticleTest < ActiveSupport::TestCase\n  test \"a Date\" do\n    article = Article.new(created_at: Date.new(2026, 1, 2))\n    assert_equal Time.utc(2026, 1, 2), article.created_at\n  end\nend\n",
        )
        .run_test(FILE)
        .assert_passes();
}
