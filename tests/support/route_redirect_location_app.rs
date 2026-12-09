//! A routing `redirect(…)` answers an absolute Location, as Rails 8.1.4's `ActionDispatch::Routing::Redirect` does: a
//! path takes the request's scheme and host (`/u` → `http://www.example.com/users`), rooted first when it is relative
//! (`~%{user}/threads`), and a URL stays as written. Shared by
//! `emit_and_run::route_redirect_location` (ruby) and `spinel_toolchain::route_redirect_location` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/route_redirects_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  get \"/u\", to: redirect(\"/articles\")\n  get \"/legacy/:id\", to: redirect(\"/articles/%{id}\", status: 302)\n  get \"/posts\", to: redirect(path: \"/articles\")\n  get \"/outside\", to: redirect(\"https://other.test/landing\")\n  get \"/threads/:user\", to: redirect(\"~%{user}/threads\", status: 301)\n  get \"/next\", to: redirect(\"login?next=https://auth.example\")\n",
        )
        .write(
            TEST,
            r#"require "test_helper"

class RouteRedirectsControllerTest < ActionDispatch::IntegrationTest
  test "a routing redirect's Location is absolute" do
    get "/u"
    assert_response 301
    assert_equal "http://www.example.com/articles", response.location
    get "/legacy/7"
    assert_response 302
    assert_equal "http://www.example.com/articles/7", response.location
    get "/posts?page=2"
    assert_equal "http://www.example.com/articles?page=2", response.location
    get "/outside"
    assert_equal "https://other.test/landing", response.location
    get "/threads/test"
    assert_response 301
    assert_equal "http://www.example.com/~test/threads", response.location
    get "/next"
    assert_equal "http://www.example.com/login?next=https://auth.example", response.location
  end
end
"#,
        )
}
