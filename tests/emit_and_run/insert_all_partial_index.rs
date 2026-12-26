//! `insert_all` leaves a partial unique index's conflicts to the database, as Rails does (#1945).

#[path = "../support/prerequisite.rs"]
mod prerequisite;

use super::insert_all_partial_index_app as contract;
use std::path::Path;

#[test]
fn a_partial_unique_index_skips_only_the_rows_it_covers() {
    let run = contract::app().run_ruby(contract::DRIVER);
    run.assert_passes();
    assert_eq!(run.stdout, contract::EXPECTED, "stderr:\n{}", run.stderr);
}

#[test]
fn the_expected_values_are_rails_own() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/rails_oracle.rb");
    let script = format!(
        r#"require {helper:?}
unless RailsOracle.available?("activerecord", sqlite3: ">= 2.9")
  warn "skipping insert_all_partial_index oracle: #{{RailsOracle.label}} needs activerecord and sqlite3"
  exit 77
end
RailsOracle.activate("activerecord", sqlite3: ">= 2.9")
require "active_record"
ActiveRecord::Base.establish_connection(adapter: "sqlite3", database: ":memory:")
ActiveRecord::Schema.verbose = false
{}{}{}{}{}{}{}"#,
        contract::SCHEMA, contract::MEMBER, contract::SEAT, contract::PARCEL, contract::SPECIAL, contract::SERVICE, contract::DRIVER,
    );
    let Some(out) = prerequisite::output_of(std::process::Command::new("ruby").args(["-e", &script])) else {
        return;
    };
    if out.status.code() == Some(77) {
        prerequisite::missing(String::from_utf8_lossy(&out.stderr).trim());
        return;
    }
    assert!(out.status.success(), "stderr:\n{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout), contract::EXPECTED);
}
