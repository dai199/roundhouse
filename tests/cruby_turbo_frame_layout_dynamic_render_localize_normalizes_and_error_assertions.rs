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
    t.integer "age"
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
    get :fresh_page, on: :collection
    get :public_cached, on: :collection
    get :private_cached, on: :collection
    get :revalidate_cached, on: :collection
    get :no_cache_page, on: :collection
    get :stale_lm_page, on: :collection
    get :no_store_page, on: :collection
    get :dynamic_opts, on: :collection
    get :dynamic_to_string, on: :collection
  end
  resources :modals, only: [:index]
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

  def fresh_page
    @items = ["Fresh"]
    expires_in 60, public: true
    fresh_when(etag: "v1")
    render :index unless performed?
  end

  def public_cached
    @items = ["Pub"]
    expires_in 60, public: true
    render :index
  end

  def private_cached
    @items = ["Priv"]
    expires_in 60
    render :index
  end

  def revalidate_cached
    @items = ["Reval"]
    expires_in 0
    render :index
  end

  def no_cache_page
    @items = ["NoCache"]
    response.headers["Cache-Control"] = "no-cache"
    render :index
  end

  def stale_lm_page
    @items = ["StaleLM"]
    if stale?(last_modified: Time.utc(2026, 1, 1, 12, 0, 0))
      render :index
    end
  end

  def no_store_page
    @items = ["NoStore"]
    no_store
    render :index
  end

  def dynamic_opts
    @items = ["Before"]
    @eval_count = 0
    render(frame_template || "index", status: update_items_for_render)
  end

  def dynamic_to_string
    @items = ["Str"]
    @eval_count = 0
    body = render_to_string(frame_template || "index", status: bump_to_string_counter)
    render plain: "count=#{@eval_count}|#{body}"
  end

  private

  def update_items_for_render
    @items = ["AfterOpt"]
    :ok
  end

  def bump_to_string_counter
    @eval_count += 10
    :ok
  end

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

const MODAL_LAYOUT_HTML: &str = r#"<turbo-frame id="modal-shell"><%= yield %></turbo-frame>"#;

const MODALS_CONTROLLER_RB: &str = r#"
class ModalsController < ApplicationController
  layout "modal"

  def index
    @label = "InsideModal"
  end
end
"#;

const MODALS_INDEX_HTML: &str = r#"<p class="modal-body"><%= @label %></p>"#;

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

    # Conditional GET ETag varies between full-page and Turbo-Frame responses,
    # and early 304 preserves Vary: Turbo-Frame
    get fresh_page_items_path
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"
    full_etag = response.headers["ETag"]
    assert full_etag
    get fresh_page_items_path, headers: { "Turbo-Frame" => "item-results", "If-None-Match" => full_etag }
    assert_response :success
    frame_etag = response.headers["ETag"]
    refute_equal full_etag, frame_etag
    get fresh_page_items_path, headers: { "Turbo-Frame" => "item-results", "If-None-Match" => frame_etag }
    assert_response :not_modified
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"

    # Both public and cacheable private implicit-layout actions carry Vary: Turbo-Frame
    get public_cached_items_path
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"
    get public_cached_items_path, headers: { "Turbo-Frame" => "item-results" }
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"

    get private_cached_items_path
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"
    get private_cached_items_path, headers: { "Turbo-Frame" => "item-results" }
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"

    # Revalidatable responses (`expires_in 0`, `no-cache`, `stale?(last_modified:)`)
    # also carry Vary: Turbo-Frame; `no-store` omits it
    get revalidate_cached_items_path
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"

    get no_cache_page_items_path
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"

    get stale_lm_page_items_path, headers: { "Turbo-Frame" => "item-results" }
    assert_response :success
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"
    lm = response.headers["Last-Modified"]
    assert lm
    get stale_lm_page_items_path, headers: { "Turbo-Frame" => "item-results", "If-Modified-Since" => lm }
    assert_response :not_modified
    assert_includes response.headers["Vary"].to_s, "Turbo-Frame"

    get no_store_page_items_path
    assert_response :success
    refute_includes response.headers["Vary"].to_s, "Turbo-Frame"

    # Class-declared `layout "modal"` is preserved even on Turbo-Frame requests
    get modals_path, headers: { "Turbo-Frame" => "modal-shell" }
    assert_response :success
    assert_includes response.body, '<turbo-frame id="modal-shell"><p class="modal-body">InsideModal</p></turbo-frame>'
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

    get dynamic_opts_items_path, headers: { "Turbo-Frame" => "item-results" }
    assert_response :success
    assert_includes response.body, ">AfterOpt</turbo-frame>"

    get dynamic_to_string_items_path, headers: { "Turbo-Frame" => "item-results" }
    assert_response :success
    assert_includes response.body, "count=11|"
  end

  test "I18n.l expands localized month, day, meridian names, width, case flags, and locale option" do
    prev = I18n.locale
    begin
      I18n.locale = :"pt-BR"
      date = Date.new(2026, 11, 1)
      assert_equal "nov/2026", I18n.l(date, format: :short_month)
      assert_equal "NOV/2026", I18n.l(date, format: "%^b/%Y")
      assert_equal "%b novembro", I18n.l(date, format: "%%b %B")
      assert_equal "dom, domingo", I18n.l(date, format: "%a, %A")
      assert_equal "Nov/2026", I18n.l(date, format: :short_month, locale: :en)
      # Directives outside i18n's localization rules (`%h`, width/flag-modified) pass through to strftime
      assert_equal "Nov /     November", I18n.l(date, format: "%h / %12B")
      assert_equal "0000November", I18n.l(date, format: "%012B")
      assert_equal "November", I18n.l(date, format: "%-12B")
      assert_equal "NOV", I18n.l(date, format: "%#b")
      pm_time = Time.utc(2026, 11, 1, 15, 0)
      assert_equal "15:00 TARDE", I18n.l(pm_time, format: "%H:%M %p")
      assert_equal "15:00 tarde", I18n.l(pm_time, format: "%H:%M %P")
      assert_equal "15:00 PM", I18n.l(pm_time, format: "%H:%M %p", locale: :en)
      assert_equal "15:00 pm", I18n.l(pm_time, format: "%H:%M %#p", locale: :en)
      assert_equal "15:00 PM", I18n.l(pm_time, format: "%H:%M %#P", locale: :en)
    ensure
      I18n.locale = prev
    end
  end

  test "normalizes applies to test finders, ranges, and normalize_value_for, plus clear_cache! and SQLite3Adapter.new" do
    account = Account.create!(email: "  Ada@Example.COM ", age: 30)
    assert_equal "ada@example.com", account.email
    assert_equal account, Account.find_by(email: "  ADA@EXAMPLE.COM ")
    assert_equal 1, Account.where(email: "  ADA@EXAMPLE.COM ").count
    assert_equal 1, Account.where(email: "A".."Z").count
    assert_equal "ada@example.com", Account.normalize_value_for(:email, "  Ada@Example.COM ")
    attr_name = [:email].first
    assert_equal "ada@example.com", Account.normalize_value_for(attr_name, "  Ada@Example.COM ")
    age_attr = [:age].first
    assert_equal 42, Account.normalize_value_for(age_attr, "42")

    assert_nil ActiveRecord::Base.connection.clear_cache!

    Dir.mktmpdir do |dir|
      db_path = File.join(dir, "nested", "sub", "standalone.sqlite3")
      conn = ActiveRecord::ConnectionAdapters::SQLite3Adapter.new(
        ActiveRecord::Base.connection_db_config.configuration_hash.merge(
          database: db_path,
          timeout: 500,
          pragmas: { journal_mode: "wal", secure_delete: true }
        )
      )
      begin
        assert File.directory?(File.dirname(db_path))
        assert_equal 1, conn.select_value("PRAGMA foreign_keys").to_i
        assert_equal 1, conn.select_value("PRAGMA secure_delete").to_i
        conn.execute("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)")
        conn.execute("INSERT INTO notes (body) VALUES (#{conn.quote("hello's")})")
        assert_equal [["hello's"]], conn.select_rows("SELECT body FROM notes")
        res = conn.exec_query("SELECT ? AS n, ? AS n", "SQL", [7, 8])
        assert_equal ["n", "n"], res.columns
        assert_equal [[7, 8]], res.rows
        upd = conn.exec_query("UPDATE notes SET body = ? WHERE body = ?", "SQL", ["updated", "hello's"])
        assert_equal 1, upd.affected_rows
        pragma_res = conn.exec_query("PRAGMA foreign_keys = ON")
        assert_equal 0, pragma_res.affected_rows
        assert_equal [["updated"]], conn.select_rows("SELECT body FROM notes")

        # Configured timeout waits for a brief competing write lock instead of failing immediately.
        conn.execute("BEGIN IMMEDIATE")
        waiter_err = nil
        ready = Queue.new
        waiter_thread = Thread.new do
          waiter = ActiveRecord::ConnectionAdapters::SQLite3Adapter.new(
            database: db_path,
            timeout: 1000
          )
          begin
            ready << true
            waiter.execute("INSERT INTO notes (body) VALUES ('after-wait')")
          rescue StandardError => e
            waiter_err = e
          ensure
            waiter.disconnect!
          end
        end
        begin
          ready.pop
          sleep 0.05
        ensure
          conn.execute("COMMIT")
          waiter_thread.join
        end
        raise waiter_err if waiter_err
        assert_equal [["updated"], ["after-wait"]], conn.select_rows("SELECT body FROM notes ORDER BY id")

        # Explicit pragma overrides the configured timeout.
        pragma_conn = ActiveRecord::ConnectionAdapters::SQLite3Adapter.new(
          database: db_path,
          timeout: 5000,
          pragmas: { busy_timeout: 250 }
        )
        begin
          assert_equal 250, pragma_conn.select_value("PRAGMA busy_timeout").to_i
        ensure
          pragma_conn.disconnect!
        end
      ensure
        conn.disconnect!
      end

      ro_conn = ActiveRecord::ConnectionAdapters::SQLite3Adapter.new(database: "file:#{db_path}?mode=ro")
      begin
        assert_equal [["updated"], ["after-wait"]], ro_conn.select_rows("SELECT body FROM notes ORDER BY id")
        assert_raises(ActiveRecord::StatementInvalid) do
          ro_conn.execute("INSERT INTO notes (body) VALUES ('blocked')")
        end
      ensure
        ro_conn.disconnect!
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
            .write("app/controllers/modals_controller.rb", MODALS_CONTROLLER_RB)
            .write("app/views/layouts/application.html.erb", APP_LAYOUT_HTML)
            .write("app/views/layouts/modal.html.erb", MODAL_LAYOUT_HTML)
            .write("app/views/items/index.html.erb", ITEMS_INDEX_HTML)
            .write("app/views/items/list_results.html.erb", ITEMS_LIST_RESULTS_HTML)
            .write("app/views/items/list_page.html.erb", ITEMS_LIST_PAGE_HTML)
            .write("app/views/modals/index.html.erb", MODALS_INDEX_HTML)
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
