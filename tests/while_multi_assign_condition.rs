//! A `while` / `until` whose condition is a multiple assignment keeps the
//! parentheses Ruby needs: `while (a, b = list.pop)` is valid, and
//! `while a, b = list.pop` is a syntax error. The emit wrote the condition
//! bare, so a source file holding this loop (common in gems, e.g. a
//! worklist drained with `while (node, depth = stack.pop)`) came out
//! unparseable.

use std::collections::HashMap;
use std::path::PathBuf;

use roundhouse::emit::ruby;
use roundhouse::ingest::ingest_app_from_tree;

const SCHEMA: &str = r#"ActiveRecord::Schema.define do
  create_table "widgets", force: :cascade do |t|
    t.string "name"
  end
end
"#;

const WIDGET: &str = r##"class Widget < ApplicationRecord
  def self.drain(pairs)
    out = []
    while (name, size = pairs.pop)
      out << "#{name}:#{size}"
    end
    out
  end

  def self.fill(pairs)
    out = []
    until (name, size = pairs.shift).nil?
      out << name
    end
    out
  end
end
"##;

fn emitted_widget() -> String {
    let tree: HashMap<PathBuf, Vec<u8>> = [
        ("config/routes.rb", "Rails.application.routes.draw do\nend\n"),
        ("db/schema.rb", SCHEMA),
        ("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n"),
        ("app/models/widget.rb", WIDGET),
    ]
    .into_iter()
    .map(|(p, c)| (PathBuf::from(p), c.as_bytes().to_vec()))
    .collect();
    let app = ingest_app_from_tree(tree).expect("ingest");
    let mut files = ruby::emit_lowered_models(&app);
    files.extend(ruby::emit_library(&app));
    files
        .into_iter()
        .find(|f| f.path.to_string_lossy().ends_with("widget.rb"))
        .map(|f| f.content)
        .expect("widget.rb is emitted")
}

#[test]
fn a_multi_assign_while_condition_keeps_its_parentheses() {
    let src = emitted_widget();
    assert!(src.contains("while (name, size = pairs.pop)"), "{src}");
    assert!(!src.contains("while name, size ="), "{src}");
    let parsed = ruby_prism::parse(src.as_bytes());
    assert!(parsed.errors().next().is_none(), "the emitted widget.rb does not parse:\n{src}");
}
