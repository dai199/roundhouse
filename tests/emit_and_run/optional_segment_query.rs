use super::emit_and_run;

/// The one link of the app that needs a query suffix: a Hash where the route's optional segment would go.
#[test]
fn a_hash_in_an_optional_segments_place_is_the_query() {
    let test = r#"require "test_helper"

class ArticlesControllerTest < ActionDispatch::IntegrationTest
  test "the hash is the query" do
    get articles_url
    assert_response :success
    assert_includes response.body, %(href="/top?q=rust")
  end
end
"#;
    emit_and_run::real_blog()
        .edit("config/routes.rb", "  resources :articles", "  get \"/top(/:length)\", to: \"articles#index\", as: :top\n  resources :articles")
        .edit("app/controllers/articles_controller.rb", "  def index\n", "  def index\n    @back = { q: \"rust\" }\n")
        .write("app/views/articles/index.html.erb", "<%= link_to \"Back\", top_path(@back) %>\n")
        .write("test/controllers/articles_controller_test.rb", test)
        .run_test("test/controllers/articles_controller_test.rb")
        .assert_passes();
}
