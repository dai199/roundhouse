//! `redirect_back_or_to` goes back to a Referer whose host is the request's, as Rails' `_url_host_allowed?` checks
//! it: the scheme aside (lobsters' save and hide redirect back over a proxy's other scheme), a bare path allowed, and
//! another host or a `//host` path refused for the fallback. Shared by `emit_and_run::redirect_back_host` (ruby) and
//! `spinel_toolchain::redirect_back_host` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/backs_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  post \"/back\", to: \"backs#create\"\n",
        )
        .write(
            "app/controllers/backs_controller.rb",
            "class BacksController < ApplicationController\n  skip_forgery_protection\n\n  def create\n    redirect_back_or_to \"/fallback\"\n  end\nend\n",
        )
        .write(
            TEST,
            r#"require "test_helper"

class BacksControllerTest < ActionDispatch::IntegrationTest
  test "redirect_back_or_to checks the referer's host" do
    post "/back", headers: { "Referer" => "http://www.example.com/same" }
    assert_equal "http://www.example.com/same", response.location
    post "/back", headers: { "Referer" => "https://www.example.com/other-scheme" }
    assert_equal "https://www.example.com/other-scheme", response.location
    post "/back", headers: { "Referer" => "/bare" }
    assert_equal "http://www.example.com/bare", response.location
    post "/back", headers: { "Referer" => "//evil.example/x" }
    assert_equal "http://www.example.com/fallback", response.location
    post "/back", headers: { "Referer" => "http://evil.example/x" }
    assert_equal "http://www.example.com/fallback", response.location
    post "/back", headers: { "Referer" => "/search?next=https://other.example/x" }
    assert_equal "http://www.example.com/search?next=https://other.example/x", response.location
    post "/back", headers: { "Referer" => "/\\evil.example/x" }
    assert_equal "http://www.example.com/fallback", response.location
    post "/back", headers: { "Referer" => "http://www.example.com:3000/port" }
    assert_equal "http://www.example.com:3000/port", response.location
    post "/back", headers: { "Referer" => "http://user@www.example.com/u" }
    assert_equal "http://user@www.example.com/u", response.location
    post "/back", headers: { "Referer" => "//www.example.com/proto" }
    assert_equal "//www.example.com/proto", response.location
    post "/back", headers: { "Referer" => "http://www.example.com:bad/x" }
    assert_equal "http://www.example.com/fallback", response.location
    post "/back", headers: { "Referer" => "http://www.example.com:/empty-port" }
    assert_equal "http://www.example.com:/empty-port", response.location
    post "/back", headers: { "Referer" => "///x" }
    assert_equal "http://www.example.com/fallback", response.location
    ["/\t/evil.example/x", "/a%zz", "/a[b", "http://www.example.com/a<b"].each do |unparsed|
      post "/back", headers: { "Referer" => unparsed }
      assert_equal "http://www.example.com/fallback", response.location, unparsed.inspect
    end
    post "/back", headers: { "Referer" => "/a%2Fb" }
    assert_equal "http://www.example.com/a%2Fb", response.location
    host! "www.example.com:3000"
    post "/back", headers: { "Referer" => "http://www.example.com:3000/same-port" }
    assert_equal "http://www.example.com:3000/same-port", response.location
  end
end
"#,
        )
}
