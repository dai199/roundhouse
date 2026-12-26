//! `record.toggle(:attr)` sets the attribute to the negation of its query
//! method and answers the record without saving; `toggle!(:attr)` saves
//! it, as Rails' Persistence does. The expected values are ActiveRecord
//! 8.1.4's answers.

use super::emit_and_run;

fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", r##"class ApplicationRecord < ActiveRecord::Base
  self.abstract_class = true
end
"##)
        .write("app/models/task.rb", r##"class Task < ApplicationRecord
  def open?
    true
  end

  def archived
    true
  end
end
"##)
        .write("app/models/probe.rb", r##"module Probe
  def self.check(label, ok)
    raise "#{label} differs from Rails" unless ok
  end

  def self.run
    t = Task.create!(title: "sweep", done: false)
    back = t.toggle(:done)
    check("toggle answers the record", back.equal?(t))
    check("toggle flips", t.done == true)
    check("toggle leaves the row", Task.find(t.id).done == false)
    t.reload
    # Rails: true, and the row reads true
    check("toggle! answers true", t.toggle!(:done) == true)
    check("toggle! saves", Task.find(t.id).done == true)
    blank = Task.new(title: "dust", done: nil)
    blank.toggle(:done)
    check("nil toggles to true", blank.done == true)
  end

  def self.own
    # Not the column: a method of the app's own is asked.
    counted = Task.new(title: "count", open: false)
    check("a predicate of the app's", counted.toggle(:open).open == false)
    # Nothing names this one's query method, which asks the reader.
    counted.toggle(:archived)
    check("a reader of the app's", counted.read_attribute(:archived) == false)
  end
end
"##)
        .write("db/schema.rb", r##"ActiveRecord::Schema.define do
  create_table "tasks", force: :cascade do |t|
    t.string "title"
    t.boolean "done"
    t.boolean "open"
    t.boolean "archived"
  end
end
"##)
}

const SCRIPT: &str = "Probe.run\nputs \"probe passed\"\n";

#[test]
fn toggle_flips_an_attribute_by_its_query_method() {
    // Not on Spinel, which calls no method by a name it holds: its shared `toggle` reads the column.
    let run = app().run_ruby(&format!("Probe.own\n{SCRIPT}"));
    run.assert_passes();
    assert!(run.stdout.contains("probe passed"), "{}", run.stdout);
}

#[test]
#[ignore = "requires the Spinel toolchain"]
fn toggle_flips_an_attribute_by_its_query_method_on_spinel() {
    let run = app().run_spinel_with_db(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("probe passed"), "{}", run.stdout);
}
