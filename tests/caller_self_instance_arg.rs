//! A `SelfInstance` argument is the caller's instance, not the callee's.
//!
//! `Box.new.take(new)` in `Thing.go` passes a Thing. Recorded as the bare
//! `SelfInstance`, `take`'s parameter was later pinned to its own owner and
//! typed as a Box.

use roundhouse::analyze::{diagnose, Analyzer, DiagnosticKind};

fn errors(models: &[(&str, &str)]) -> Vec<String> {
    let mut tree: std::collections::HashMap<std::path::PathBuf, Vec<u8>> = [
        ("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\nend\n"),
        (
            "db/schema.rb",
            "ActiveRecord::Schema.define(version: 1) do\n  create_table \"things\", force: :cascade do |t|\n    t.string \"name\"\n  end\n  create_table \"boxes\", force: :cascade do |t|\n    t.string \"label\"\n  end\nend\n",
        ),
    ]
    .iter()
    .map(|(p, c)| (std::path::PathBuf::from(p), c.as_bytes().to_vec()))
    .collect();
    for (p, c) in models {
        tree.insert(std::path::PathBuf::from(p), c.as_bytes().to_vec());
    }
    let mut app = roundhouse::ingest::ingest_app_from_tree(tree).expect("ingest tree");
    Analyzer::new(&app).analyze(&mut app);
    diagnose(&app)
        .into_iter()
        .filter(|d| matches!(d.kind, DiagnosticKind::IncompatibleBinop { .. } | DiagnosticKind::SendDispatchFailed { .. }))
        .map(|d| format!("{:?}", d.kind))
        .collect()
}

#[test]
fn a_new_passed_from_another_class_is_that_classes_instance() {
    let wrong: Vec<_> = ["take(new)", "take_kw(x: new)", "take_kw(**{ x: 1 }.merge(x: new))"]
        .into_iter()
        .map(|call| {
            (
                call,
                errors(&[
                    ("app/models/thing.rb", &format!("class Thing < ApplicationRecord\n  def shout\n    name\n  end\n\n  def self.go\n    Box.new.{call}\n  end\nend\n")),
                    ("app/models/box.rb", "class Box < ApplicationRecord\n  def take(x)\n    x.shout\n  end\n\n  def take_kw(x:)\n    x.shout\n  end\nend\n"),
                ]),
            )
        })
        .filter(|(_, found)| !found.is_empty())
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn the_callers_instance_still_checks_the_callee() {
    let found = errors(&[
        ("app/models/thing.rb", "class Thing < ApplicationRecord\n  def self.go\n    Box.new.take(new)\n  end\nend\n"),
        ("app/models/box.rb", "class Box < ApplicationRecord\n  def take(x)\n    x.shout\n  end\nend\n"),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
}

// Not pinned to the owner: on its own receiver the callee's `instance` is the caller's, and a subclass narrows both alike.
#[test]
fn a_call_on_its_own_receiver_keeps_the_instance_type() {
    let source = "class Widget\n  def self.adopt(x)\n    x\n  end\n\n  def self.go\n    adopt(new)\n    self.adopt(new)\n  end\nend\n";
    let classes = roundhouse::ingest::ingest_library_classes(source.as_bytes(), "widget.rb").expect("ingest");
    let mut app = roundhouse::App::new();
    app.library_classes.extend(classes);
    Analyzer::new(&app).analyze(&mut app);
    let (files, _) = roundhouse::emit::diagnostics::scope(|| roundhouse::emit::ruby::emit_library(&app));
    let rbs = files.iter().find(|f| f.path.ends_with("widget.rbs")).map(|f| f.content.clone()).expect("widget.rbs");
    assert!(rbs.contains("def self.adopt: (instance x) -> instance"), "{rbs}");
}
