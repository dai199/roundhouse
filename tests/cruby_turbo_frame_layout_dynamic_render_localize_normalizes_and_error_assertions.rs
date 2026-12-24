//! End-to-end CRuby parity tests for:
//! 1. Turbo-Frame automatic frame layout (`Turbo::Frames::FrameRequest`) skipping
//!    the application layout on `Turbo-Frame` requests while preserving `content_for(:head)`
//!    and honoring explicit `layout: "application"`.
//! 2. Dynamic positional template expressions (`render(frame_template)`) evaluating the
//!    target expression once and matching bare `"stem"` and `"dir/stem"` controller templates.
//! 3. Localized `I18n.l` / `ActionView::ViewHelpers.localize` expanding `%a`, `%A`, `%b`,
//!    `%h`, `%B`, `%p`, `%P`, case flags, `%%`, and `locale:`.
//! 4. `normalizes` finder/where/`normalize_value_for` lowering inside test modules,
//!    runtime `Model.normalize_value_for` fallback, `Connection#clear_cache!`, and
//!    `ActiveRecord::ConnectionAdapters::SQLite3Adapter.new(config)` with `pragmas:`.
//! 5. `ActiveSupport::Testing::ErrorReporterAssertions` (`capture_error_reports`,
//!    `assert_error_reported`, `assert_no_error_reported`).

#[path = "support/emit_and_run.rs"]
mod emit_and_run;

const SCHEMA: &str = r#"
ActiveRecord::Schema[8.1].define(version: 2026_01_04_000001) do
  create_table "accounts", force: :cascade do |t|
    t.string "email", null: false
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
  end
end
"#;

const ACCOUNT_RB: &str = r#"
class Account < ApplicationRecord
  normalizes :email, with: ->(e) { e.strip.downcase }
  validates :email, presence: true
end
"#;

const ROUTES_RB: &str = r#"
Rails.application.routes.draw do
  resources :items, only: [:index] do
    get :forced_layout, on: :collection
  end
end
"#;

const ITEMS_CONTROLLER_RB: &str = r#"
class ItemsController < ApplicationController
  RESULTS_FRAME = "item-results".freeze

  def index
    @items = ["Alpha", "Beta"]
    @eval_count = 0
    render(frame_template) if frame_template
  end

  def forced_layout
    @items = ["Forced"]
    render :index, layout: "application"
  end

  private

  def frame_template
    @eval_count += 1
    if turbo_frame_request_id == RESULTS_FRAME
      "list_results"
    elsif turbo_frame_request? && params[:page].to_i > 1
      "items/list_page"
    end
  end
end
"#;

const APP_LAYOUT_HTML: &str = r#"<!DOCTYPE html>
<html>
  <head><%= yield :head %></head>
  <body>
    <nav class="app-nav">Main Navigation</nav>
    <main><%= yield %></main>
  </body>
</html>
"#;

const ITEMS_INDEX_HTML: &str = r#"<% content_for(:head) do %><meta name="view" content="index"><% end %>
<section class="items-page"><%= @items.join(",") %></section>
"#;

const ITEMS_LIST_RESULTS_HTML: &str = r#"<% content_for(:head) do %><meta name="view" content="results"><% end %>
<turbo-frame id="item-results" data-evals="<%= @eval_count %>"><%= @items.join("|") %></turbo-frame>
"#;

const ITEMS_LIST_PAGE_HTML: &str = r#"<turbo-frame id="item-page-2" data-evals="<%= @eval_count %>">Page 2</turbo-frame>"#;

const LOCALE_EN_YML: &str = r#"
en:
  date:
    formats:
      short_month: "%b/%Y"
    abbr_month_names: [~, Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec]
    month_names: [~, January, February, March, April, May, June, July, August, September, October, November, December]
    abbr_day_names: [Sun, Mon, Tue, Wed, Thu, Fri, Sat]
    day_names: [Sunday, Monday, Tuesday, Wednesday, Thursday, Friday, Saturday]
  time:
    am: "am"
    pm: "pm"
"#;

const LOCALE_PT_BR_YML: &str = r#"
pt-BR:
  date:
    formats:
      short_month: "%b/%Y"
    abbr_month_names: [~, jan, fev, mar, abr, mai, jun, jul, ago, set, out, nov, dez]
    month_names: [~, janeiro, fevereiro, março, abril, maio, junho, julho, agosto, setembro, outubro, novembro, dezembro]
    abbr_day_names: [dom, seg, ter, qua, qui, sex, sáb]
    day_names: [domingo, segunda-feira, terça-feira, quarta-feira, quinta-feira, sexta-feira, sábado]
  time:
    am: "manhã"
    pm: "tarde"
"#;

const TEST_HELPER_RB: &str = r#"
ENV["RAILS_ENV"] ||= "test"
require_relative "../config/environment"
require "rails/test_help"

class ActiveSupport::TestCase
  parallelize(workers: 1)
end
"#;

const SUITE_TEST_RB: &str = r##"
require "test_helper"
require "tmpdir"

class ParityBatchITest < ActionDispatch::IntegrationTest
  test "turbo frame requests skip application layout while preserving head content and explicit layout" do
    get items_path
    assert_response :success
    assert_includes response.body, '<nav class="app-nav">Main Navigation</nav>'
    assert_includes response.body, '<section class="items-page">Alpha,Beta</section>'

    get items_path, headers: { "Turbo-Frame" => "other-frame" }
    assert_response :success
    refute_includes response.body, '<nav class="app-nav">'
    assert_includes response.body, '<meta name="view" content="index">'
    assert_includes response.body, '<section class="items-page">Alpha,Beta</section>'

    get forced_layout_items_path, headers: { "Turbo-Frame" => "other-frame" }
    assert_response :success
    assert_includes response.body, '<nav class="app-nav">Main Navigation</nav>'
    assert_includes response.body, '<section class="items-page">Forced</section>'
  end

  test "dynamic render(frame_template) dispatches bare and controller-qualified templates once" do
    get items_path, headers: { "Turbo-Frame" => "item-results" }
    assert_response :success
    refute_includes response.body, '<nav class="app-nav">'
    assert_includes response.body, '<meta name="view" content="results">'
    assert_includes response.body, '<turbo-frame id="item-results" data-evals="2">Alpha|Beta</turbo-frame>'

    get items_path(page: 2), headers: { "Turbo-Frame" => "item-page-2" }
    assert_response :success
    refute_includes response.body, '<nav class="app-nav">'
    assert_includes response.body, '<turbo-frame id="item-page-2" data-evals="2">Page 2</turbo-frame>'
  end

  test "I18n.l expands localized month, day, meridian names, case flags, and locale option" do
    prev = I18n.locale
    begin
      I18n.locale = :"pt-BR"
      date = Date.new(2026, 11, 1)
      assert_equal "nov/2026", I18n.l(date, format: :short_month)
      assert_equal "NOV/2026", I18n.l(date, format: "%^b/%Y")
      assert_equal "%b novembro", I18n.l(date, format: "%%b %B")
      assert_equal "dom, domingo", I18n.l(date, format: "%a, %A")
      assert_equal "Nov/2026", I18n.l(date, format: :short_month, locale: :en)
      assert_equal "15:00 tarde", I18n.l(Time.utc(2026, 11, 1, 15, 0), format: "%H:%M %p")
    ensure
      I18n.locale = prev
    end
  end

  test "normalizes applies to test finders and normalize_value_for, plus clear_cache! and SQLite3Adapter.new" do
    account = Account.create!(email: "  Ada@Example.COM ")
    assert_equal "ada@example.com", account.email
    assert_equal account, Account.find_by(email: "  ADA@EXAMPLE.COM ")
    assert_equal 1, Account.where(email: "  ADA@EXAMPLE.COM ").count
    assert_equal "ada@example.com", Account.normalize_value_for(:email, "  Ada@Example.COM ")
    attr_name = [:email].first
    assert_equal "ada@example.com", Account.normalize_value_for(attr_name, "  Ada@Example.COM ")

    assert_nil ActiveRecord::Base.connection.clear_cache!

    Dir.mktmpdir do |dir|
      db_path = File.join(dir, "standalone.sqlite3")
      conn = ActiveRecord::ConnectionAdapters::SQLite3Adapter.new(
        ActiveRecord::Base.connection_db_config.configuration_hash.merge(
          database: db_path,
          pragmas: { journal_mode: "wal", secure_delete: true }
        )
      )
      begin
        assert_equal 1, conn.select_value("PRAGMA secure_delete").to_i
        conn.execute("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)")
        conn.execute("INSERT INTO notes (body) VALUES (#{conn.quote("hello's")})")
        assert_equal [["hello's"]], conn.select_rows("SELECT body FROM notes")
      ensure
        conn.disconnect!
      end
    end
  end

  test "ErrorReporterAssertions captures and asserts Rails.error reports" do
    reports = capture_error_reports do
      Rails.error.handle { raise RuntimeError, "transient failure" }
    end
    assert_equal 1, reports.length
    assert_equal "transient failure", reports.first.error.message
    assert_equal true, reports.first.handled?
    assert_equal :warning, reports.first.severity

    reported = assert_error_reported(RuntimeError) do
      Rails.error.report(RuntimeError.new("direct report"))
    end
    assert_equal "direct report", reported.error.message

    assert_no_error_reported(ArgumentError) do
      Rails.error.report(RuntimeError.new("different class"))
    end
  end
end
"##;

#[test]
fn cruby_turbo_frame_layout_dynamic_render_localize_normalizes_and_error_assertions() {
    let app = || {
        emit_and_run::empty_app()
            .write("db/schema.rb", SCHEMA)
            .write(
                "app/controllers/application_controller.rb",
                "class ApplicationController < ActionController::Base\nend\n",
            )
            .write(
                "app/models/application_record.rb",
                "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n",
            )
            .write("app/models/account.rb", ACCOUNT_RB)
            .write("app/controllers/items_controller.rb", ITEMS_CONTROLLER_RB)
            .write("app/views/layouts/application.html.erb", APP_LAYOUT_HTML)
            .write("app/views/items/index.html.erb", ITEMS_INDEX_HTML)
            .write("app/views/items/list_results.html.erb", ITEMS_LIST_RESULTS_HTML)
            .write("app/views/items/list_page.html.erb", ITEMS_LIST_PAGE_HTML)
            .write("config/locales/en.yml", LOCALE_EN_YML)
            .write("config/locales/pt-BR.yml", LOCALE_PT_BR_YML)
            .write("config/routes.rb", ROUTES_RB)
            .write("test/test_helper.rb", TEST_HELPER_RB)
            .write("test/models/parity_batch_i_test.rb", SUITE_TEST_RB)
    };

    let errors = app().check_errors();
    assert!(errors.is_empty(), "unexpected check errors: {errors:#?}");
    app()
        .run_tests(&["test/models/parity_batch_i_test.rb"])
        .assert_passes();
}
