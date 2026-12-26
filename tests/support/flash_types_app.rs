//! `add_flash_types` in each place a controller can declare or use a type, and what Rails 8.1.4 answers there: `TEST`
//! passes unchanged in the same app under Rails.

use super::emit_and_run;

pub const TEST_PATH: &str = "test/controllers/pages_controller_test.rb";

const FILES: &[(&str, &str)] = &[
    (
        "app/controllers/concerns/noisy.rb",
        r##"module Noisy
  extend ActiveSupport::Concern
  included do
    add_flash_types :info
  end
  def noisy_redirect(text)
    redirect_to "/p/1", info: text, error: "from concern"
  end
end
"##,
    ),
    (
        "app/controllers/pages_controller.rb",
        r##"class PagesController < ApplicationController
  include Noisy
  add_flash_types :error, :alert
  add_flash_types(*%i[error warning])
  rescue_from ArgumentError do |e|
    redirect_to "/p/1", error: "rescued #{e.message}"
  end
  before_action -> { redirect_to "/p/1", error: "filtered" }, only: :filtered
  def show; end
  def go
    redirect_to "/p/1", error: "E1", notice: "N", status: :see_other
  end
  def undeclared
    redirect_to "/p/1", nosuch: "S", error: "E"
  end
  def both
    more = { error: "F", other: "O" }
    redirect_to "/p/1", error: "E1", flash: more
  end
  def nothing
    flash[:error] = "old"
    redirect_to "/p/1", error: nil
  end
  def falsy
    flash[:error] = "old"
    message = params[:message]
    redirect_to "/p/1", error: message.present? && message, warning: message
  end
  def list
    redirect_to "/p/1", error: ["a", "b"]
  end
  def now
    flash.now[:error] = "NOW"
    render :show
  end
  def back
    redirect_back fallback_location: "/p/1", error: "B"
  end
  def back_or
    redirect_back_or_to "/p/1", error: "BO", status: 303
  end
  def local_ret
    return redirect_to("/p/1", error: "L") if params[:id].nil?
  end
  def rescued
    raise ArgumentError, "bad"
  end
  def filtered; end
  def concerned
    noisy_redirect("I")
  end
  def reader
    flash.now[:error] = "r"
    render plain: "#{error.inspect} #{warning.inspect}"
  end
  def rendered
    render :show, error: "R", status: 422
  end
end
"##,
    ),
    (
        "app/controllers/late_controller.rb",
        r##"class LateController < ApplicationController
  def go
    redirect_to "/late/show", error: "x", notice: "n"
  end
  def back
    redirect_back_or_to "/late/show", error: "x", notice: "n"
  end
  def show; end
end
"##,
    ),
    (
        "app/controllers/child_controller.rb",
        r##"class ChildController < PagesController
  add_flash_types :success
  def show; end
  def go
    redirect_to "/child/show", success: "S", error: "E"
  end
end
"##,
    ),
    (
        "app/controllers/own_controller.rb",
        r##"class OwnController < ApplicationController
  add_flash_types :error
  def go
    redirect_to "/own/show", error: "raw"
  end
  def show; end
  private
  def error
    "own"
  end
end
"##,
    ),
    (
        "app/controllers/before_controller.rb",
        r##"class BeforeController < ApplicationController
  def show
    flash.now[:error] = "z"
  end
  def error
    "own"
  end
  add_flash_types :error
end
"##,
    ),
    (
        "app/views/pages/show.html.erb",
        r##"[e=<%= error.inspect %> f=<%= flash[:error].inspect %> w=<%= warning.inspect %> i=<%= info.inspect %> n=<%= notice.inspect %> o=<%= flash[:other].inspect %>]<%= render "shared/box", error: "local" %><%= render "shared/box2" %>
"##,
    ),
    (
        "app/views/shared/_box.html.erb",
        r##"<b><%= error %></b>
"##,
    ),
    (
        "app/views/shared/_box2.html.erb",
        r##"<% if error %><i><%= error %></i><% end %>
"##,
    ),
    (
        "app/views/late/show.html.erb",
        r##"[<%= flash[:error].inspect %> <%= notice.inspect %>]
"##,
    ),
    (
        "app/views/child/show.html.erb",
        r##"[<%= success %> <%= error %>]
"##,
    ),
    (
        "app/views/own/show.html.erb",
        r##"[<%= error.inspect %> <%= flash[:error].inspect %>]
"##,
    ),
    (
        "app/views/before/show.html.erb",
        r##"[<%= error.inspect %>]
"##,
    ),
];

const ROUTES: &str = r##"  get "/p/:id" => "pages#show", as: :page, constraints: { id: /\d+/ }
  %w[go undeclared both nothing falsy list now back back_or local_ret rescued filtered concerned reader rendered].each { |a| get "/pages/#{a}" => "pages##{a}" }
  get "/late/go" => "late#go"
  get "/late/back" => "late#back"
  get "/late/show" => "late#show"
  get "/child/go" => "child#go"
  get "/child/show" => "child#show"
  get "/own/go" => "own#go"
  get "/own/show" => "own#show"
  get "/before/show" => "before#show"
"##;

pub const TEST: &str = r##"require "test_helper"

class PagesControllerTest < ActionDispatch::IntegrationTest
  # The response's own line, a redirect followed, and nothing left in the flash by the request after it.
  def seen(path)
    get path
    status = response.status
    follow_redirect! if status >= 300 && status < 400
    body = response.body.gsub("&quot;", '"').gsub("&lt;", "<")
    start = body.index("[") || body.index('"') || 0
    text = body[start..].to_s.split("</main>").first.to_s.split.join(" ")
    get "/p/1"
    assert_includes response.body, "[e=nil f=nil w=nil i=nil n=nil o=nil]"
    "#{status} #{text}"
  end

  test "each type is carried, read and shown once" do
    assert_equal '303 [e="E1" f="E1" w=nil i=nil n="N" o=nil]<b>local</b> <i>E1</i>', seen("/pages/go")
    assert_equal '302 [e="E" f="E" w=nil i=nil n=nil o=nil]<b>local</b> <i>E</i>', seen("/pages/undeclared")
    assert_equal '302 [e="F" f="F" w=nil i=nil n=nil o="O"]<b>local</b> <i>F</i>', seen("/pages/both")
    assert_equal '302 [e="old" f="old" w=nil i=nil n=nil o=nil]<b>local</b> <i>old</i>', seen("/pages/nothing")
    assert_equal '302 [e="old" f="old" w=nil i=nil n=nil o=nil]<b>local</b> <i>old</i>', seen("/pages/falsy")
    assert_equal '302 [e="m" f="m" w="m" i=nil n=nil o=nil]<b>local</b> <i>m</i>', seen("/pages/falsy?message=m")
    assert_equal '302 [e=["a", "b"] f=["a", "b"] w=nil i=nil n=nil o=nil]<b>local</b> <i>["a", "b"]</i>', seen("/pages/list")
    assert_equal '200 [e="NOW" f="NOW" w=nil i=nil n=nil o=nil]<b>local</b> <i>NOW</i>', seen("/pages/now")
    assert_equal '302 [e="B" f="B" w=nil i=nil n=nil o=nil]<b>local</b> <i>B</i>', seen("/pages/back")
    assert_equal '303 [e="BO" f="BO" w=nil i=nil n=nil o=nil]<b>local</b> <i>BO</i>', seen("/pages/back_or")
    assert_equal '302 [e="L" f="L" w=nil i=nil n=nil o=nil]<b>local</b> <i>L</i>', seen("/pages/local_ret")
    assert_equal '302 [e="rescued bad" f="rescued bad" w=nil i=nil n=nil o=nil]<b>local</b> <i>rescued bad</i>', seen("/pages/rescued")
    assert_equal '302 [e="filtered" f="filtered" w=nil i=nil n=nil o=nil]<b>local</b> <i>filtered</i>', seen("/pages/filtered")
    assert_equal '302 [e="from concern" f="from concern" w=nil i="I" n=nil o=nil]<b>local</b> <i>from concern</i>', seen("/pages/concerned")
    assert_equal '200 "r" nil', seen("/pages/reader")
    assert_equal '422 [e=nil f=nil w=nil i=nil n=nil o=nil]<b>local</b>', seen("/pages/rendered")
    assert_equal '302 [nil "n"]', seen("/late/go")
    assert_equal '302 [nil "n"]', seen("/late/back")
    assert_equal '302 [S E]', seen("/child/go")
    assert_equal '302 ["own" "raw"]', seen("/own/go")
    assert_equal '200 ["z"]', seen("/before/show")
  end
end
"##;

pub fn app() -> emit_and_run::Overlay {
    let app = emit_and_run::real_blog()
        .edit(
            "config/routes.rb",
            "    resources :comments, only: [:create, :destroy]\n  end\n",
            &format!("    resources :comments, only: [:create, :destroy]\n  end\n{ROUTES}"),
        )
        .write(TEST_PATH, TEST);
    FILES.iter().fold(app, |app, (path, text)| app.write(path, text))
}
