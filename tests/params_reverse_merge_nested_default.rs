//! `<permit-chain>.reverse_merge(k: default)` for an array or hash key the
//! chain permits (`tags: []`, `extras: {}`). Rails' `reverse_merge` keeps
//! the request's value and takes the default only for a key the request
//! left out, as it does for a scalar key (#2190). Before, the default was
//! assigned unconditionally and the struct never read the request's value
//! for that key.

#[path = "support/emit_and_run.rs"]
mod emit_and_run;

const SCHEMA: &str = r#"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "widgets", force: :cascade do |t|
    t.string "name"
    t.json "extras"
    t.json "tags"
  end
end
"#;

const PROBE: &str = r##"
def post(body)
  env = { "REQUEST_METHOD" => "POST", "PATH_INFO" => "/widgets", "QUERY_STRING" => "", "CONTENT_TYPE" => "application/json", "CONTENT_LENGTH" => body.bytesize.to_s, "rack.input" => StringIO.new(body) }
  status, _headers, out = Main.run_rack(env)
  text = +""
  out.each { |part| text << part }
  [status, text]
end
got = [post(%({"widget":{"name":"a","extras":{"x":"1"},"tags":["t"]}})), post(%({"widget":{"name":"b"}})), post(%({"widget":{"extras":{"y":"2"}}}))]
want = [
  [200, %({"name":"a","extras":{"x":"1"},"tags":["t"]})],
  [200, %({"name":"b","extras":{"d":"1"},"tags":["d"]})],
  [200, %({"name":"none","extras":{"y":"2"},"tags":["d"]})],
]
raise got.inspect unless got == want
puts "ALL OK"
"##;

fn app(helper: &str) -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n")
        .write("app/models/widget.rb", "class Widget < ApplicationRecord\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::API\nend\n")
        .write(
            "app/controllers/widgets_controller.rb",
            &format!("class WidgetsController < ApplicationController\n  def create\n    widget = Widget.create!(widget_params)\n    render json: {{ name: widget.name, extras: widget.extras, tags: widget.tags }}\n  end\n\n  private\n\n  def widget_params\n    {helper}\n  end\nend\n"),
        )
        .write("config/routes.rb", "Rails.application.routes.draw do\n  resources :widgets, only: %i[create]\nend\n")
}

#[test]
fn a_permitted_array_or_hash_key_keeps_the_requests_value() {
    app(r#"params.require(:widget).permit(:name, extras: {}, tags: []).reverse_merge(name: "none", extras: { "d" => "1" }, tags: ["d"])"#)
        .run_ruby(PROBE)
        .assert_passes();
}

/// The `expect` form names the same keys.
#[test]
fn the_expect_form_keeps_the_requests_value_too() {
    app(r#"params.expect(widget: [:name, extras: {}, tags: []]).reverse_merge(name: "none", extras: { "d" => "1" }, tags: ["d"])"#)
        .run_ruby(PROBE)
        .assert_passes();
}


/// A probe posting each body in turn and comparing the answers.
fn probe(bodies: &[&str], want: &[&str]) -> String {
    let got: Vec<String> = bodies.iter().map(|b| format!("post(%q({b}))")).collect();
    let want: Vec<String> = want.iter().map(|w| format!("[200, %q({w})]")).collect();
    format!(
        "{}\ngot = [{}]\nwant = [{}]\nraise got.inspect unless got == want\nputs \"ALL OK\"\n",
        &PROBE[..PROBE.find("got = ").unwrap()],
        got.join(", "),
        want.join(", ")
    )
}

fn app_with(helper: &str, render: &str, extra: &str) -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n")
        .write("app/models/widget.rb", "class Widget < ApplicationRecord\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::API\nend\n")
        .write(
            "app/controllers/widgets_controller.rb",
            &format!("class WidgetsController < ApplicationController\n  def create\n    widget = Widget.create!(widget_params)\n    render json: {render}\n  end\n\n  private\n\n  def widget_params\n    {helper}\n  end\n{extra}end\n"),
        )
        .write("config/routes.rb", "Rails.application.routes.draw do\n  resources :widgets, only: %i[create]\nend\n")
}

/// A nested key the struct does not carry (a filter nested deeper than
/// `nested_candidates` reads) keeps main's lowering: the default is
/// assigned, and the emitted app runs (#2459 review).
#[test]
fn a_default_for_a_nested_key_the_struct_does_not_carry_still_runs() {
    app_with(
        r#"params.require(:widget).permit(:name, extras: [:label, inner: [:id]]).reverse_merge(extras: { "d" => "1" })"#,
        "{ name: widget.name, extras: widget.extras }",
        "",
    )
    .run_ruby(&probe(&[r#"{"widget":{"name":"a"}}"#], &[r#"{"name":"a","extras":{"d":"1"}}"#]))
    .assert_passes();
}

/// A default that is not a literal is evaluated whether or not the
/// request provides the key, as Rails' Hash argument is; only its
/// assignment is conditional (#2459 review).
#[test]
fn a_computed_default_runs_when_the_request_provides_the_key() {
    app_with(
        r#"params.require(:widget).permit(:name, tags: []).reverse_merge(tags: [next_tag])"#,
        "{ tags: widget.tags, hits: @hits }",
        "\n  def next_tag\n    @hits = (@hits || 0) + 1\n    \"d\"\n  end\n",
    )
    .run_ruby(&probe(
        &[r#"{"widget":{"tags":["t"]}}"#, r#"{"widget":{"name":"b"}}"#],
        &[r#"{"tags":["t"],"hits":1}"#, r#"{"tags":["d"],"hits":1}"#],
    ))
    .assert_passes();
}

/// A carried nested key's default keeps its Ruby value: `false` stays
/// false, not the request String "false" (#2459 review).
#[test]
fn a_nested_keys_literal_default_keeps_its_value() {
    app_with(
        r#"params.require(:widget).permit(:name, extras: {}).reverse_merge(extras: false)"#,
        "{ extras: widget.extras }",
        "",
    )
    .run_ruby(&probe(&[r#"{"widget":{"name":"a"}}"#, r#"{"widget":{"extras":{"x":"1"}}}"#], &[r#"{"extras":false}"#, r#"{"extras":{"x":"1"}}"#]))
    .assert_passes();
}

/// A default of another element type joins the field's declared type,
/// as a merged-only key's does (#2459 review).
#[test]
fn a_nested_defaults_type_joins_the_field_type() {
    let (emitted, _errors) = app_with(r#"params.require(:widget).permit(:name, tags: []).reverse_merge(tags: [1])"#, "{ tags: widget.tags }", "")
        .emit(roundhouse::project::BuildTarget::Ruby);
    let sig = std::fs::read_to_string(emitted.join("sig/app/models/widget_params.rbs")).unwrap();
    let line = sig.lines().find(|l| l.contains("attr_reader tags:")).unwrap_or_else(|| panic!("{sig}"));
    assert!(line.contains("Integer") && line.contains("String"), "{line}");
}
