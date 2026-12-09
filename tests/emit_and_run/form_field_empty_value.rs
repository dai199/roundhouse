//! The Ruby lane of `support/form_field_empty_value_app.rs`, and Rails' own answer for it.

use super::form_field_empty_value_app::{EXPECTED, FIELDS, FIELDS_OF, MODEL, RECORD, SCHEMA, app, script};

#[path = "../support/prerequisite.rs"]
mod prerequisite;

#[test]
fn a_field_holding_an_empty_string_writes_it() {
    app().run_ruby(&script()).assert_passes();
}

#[test]
fn an_empty_value_matches_rails() {
    let helper = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/rails_oracle.rb");
    let script = format!(
        r##"require {helper:?}
unless RailsOracle.available?("activerecord", "actionview", "actionpack", sqlite3: ">= 2.9")
  warn "skipping empty value oracle: #{{RailsOracle.label}} needs activerecord, actionview, actionpack and sqlite3"
  exit 77
end
RailsOracle.activate("activerecord", "actionview", "actionpack", sqlite3: ">= 2.9")
require "active_record"
require "action_view"
require "action_controller"
ActiveRecord::Base.logger = nil
ActiveRecord::Migration.verbose = false
ActiveRecord::Base.establish_connection(adapter: "sqlite3", database: ":memory:")
{SCHEMA}{MODEL}ActionView::Helpers::FormHelper.form_with_generates_ids = true
ActionView::Base.remove_hidden_field_autocomplete = true
view = ActionView::Base.with_empty_template_cache.new(ActionView::LookupContext.new([]), {{}}, nil)
view.define_singleton_method(:protect_against_forgery?) {{ false }}
view.assign(entry: {RECORD})
{FIELDS_OF}print fields_of(view.render(inline: {FIELDS:?}))
"##
    );
    let output = std::process::Command::new("ruby").args(["-e", &script]).output().expect("Rails oracle");
    if output.status.code() == Some(77) {
        prerequisite::missing(String::from_utf8_lossy(&output.stderr).trim());
        return;
    }
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8_lossy(&output.stdout), EXPECTED);
}

