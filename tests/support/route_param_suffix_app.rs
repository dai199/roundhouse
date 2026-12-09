//! A route segment with a literal after its param (`/c/:id.json`, `/avatars/:name.png`) binds the param alone, as
//! Rails' dot-free segment does: lobsters' `/c/:id.json` took `/c/abc` as a param named `id.json` and answered 404,
//! where Rails passes it on to the next route. Shared by `emit_and_run::route_param_suffix` (ruby) and
//! `spinel_toolchain::route_param_suffix` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/suffix_echo_controller_test.rb";

const CONTROLLER: &str = "class SuffixEchoController < ApplicationController\n  def short\n    render plain: \"json #{params[:id]} #{params[:format]}\"\n  end\n\n  def redirect\n    render plain: \"html #{params[:id]} #{params[:format]}\"\n  end\n\n  def image\n    render plain: \"png #{params[:name]} #{params[:format].inspect}\"\n  end\nend\n";

const ROUTES: &str = "  get \"/c/:id.json\" => \"suffix_echo#short\", :format => \"json\"\n  get \"/c/:id\" => \"suffix_echo#redirect\"\n  get \"/pics/:name.png\" => \"suffix_echo#image\"\n";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit("config/routes.rb", "  root \"articles#index\"\n", &format!("  root \"articles#index\"\n{ROUTES}"))
        .write("app/controllers/suffix_echo_controller.rb", CONTROLLER)
        .write(
            TEST,
            r#"require "test_helper"

class SuffixEchoControllerTest < ActionDispatch::IntegrationTest
  test "a param followed by a literal binds the param alone" do
    get "/c/ab12"
    assert_equal "html ab12 ", response.body
    get "/c/ab12.json"
    assert_equal "json ab12 json", response.body
    get "/pics/bea-100.png"
    assert_equal "png bea-100 nil", response.body
  end
end
"#,
        )
}
