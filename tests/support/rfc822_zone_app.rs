//! `created_at.rfc822` is Rails' `to_fs(:rfc822)` on a TimeWithZone: the time in the app's `config.time_zone`, with its
//! offset (lobsters, Central Time, stamps every RSS `pubDate` this way). Shared by `emit_and_run::rfc822_zone` (ruby) and
//! `spinel_toolchain::rfc822_zone` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/rfc822_stamps_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "config/application.rb",
            "    # config.time_zone = \"Central Time (US & Canada)\"\n",
            "    config.time_zone = \"Central Time (US & Canada)\"\n",
        )
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  get \"/stamps/:id\", to: \"rfc822_stamps#show\"\n",
        )
        .write(
            "app/controllers/rfc822_stamps_controller.rb",
            "class Rfc822StampsController < ApplicationController\n  def show\n    article = Article.find(params[:id])\n    render plain: article.created_at.rfc822 + \" | \" + article.updated_at.rfc2822\n  end\nend\n",
        )
        .write(
            TEST,
            r#"require "test_helper"

class Rfc822StampsControllerTest < ActionDispatch::IntegrationTest
  test "rfc822 is the time in the app's zone" do
    article = Article.create!(title: "Stamped", body: "A body long enough to pass validation.")
    article.update_columns(created_at: Time.utc(2024, 1, 31, 17), updated_at: Time.utc(2024, 7, 4, 17, 30))
    get "/stamps/#{article.id}"
    assert_response :success
    assert_equal "Wed, 31 Jan 2024 11:00:00 -0600 | Thu, 04 Jul 2024 12:30:00 -0500", response.body
  end
end
"#,
        )
}
