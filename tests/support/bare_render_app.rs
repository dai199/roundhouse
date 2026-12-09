//! An action that calls `render` with no arguments renders its own template, as lobsters' `CabinetController#index`
//! does; the call was left as written and `/cabinet` answered 500 (`wrong number of arguments`).
//! Shared by `emit_and_run::bare_render` (ruby) and `spinel_toolchain::bare_render` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/shelves_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit("config/routes.rb", "  root \"articles#index\"\n", "  root \"articles#index\"\n  get \"/shelves\", to: \"shelves#index\"\n")
        .write("app/controllers/shelves_controller.rb", "class ShelvesController < ApplicationController\n  def index\n    @label = \"oak\"\n    render\n  end\nend\n")
        .write("app/views/shelves/index.html.erb", "<p id=\"shelf\"><%= @label %></p>\n")
        .write(
            TEST,
            r#"require "test_helper"

class ShelvesControllerTest < ActionDispatch::IntegrationTest
  test "a bare render renders the action's template" do
    get "/shelves"
    assert_response :success
    assert_includes response.body, %(<p id="shelf">oak</p>)
  end
end
"#,
        )
}
