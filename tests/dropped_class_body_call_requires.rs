//! A class-body call the emit drops adds no top-of-file `require_relative`.
//!
//! A Concern's conditional `included do` block (`has_many ... unless
//! in?([Widget])`) cannot be spliced into the includer, so the emit reports it
//! as a residue and writes it nowhere. The constant it names (`Widget`) was
//! still counted as a load-time need of the Concern, so the Concern file
//! required its own includer, which requires the Concern (`include Labelled`
//! in the class body): a require cycle. A dropped call never runs in that
//! file, so it adds no require.

use std::collections::HashMap;
use std::path::PathBuf;

use roundhouse::emit::ruby;
use roundhouse::ingest::ingest_app_from_tree;

const SCHEMA: &str = r#"ActiveRecord::Schema.define do
  create_table "widgets", force: :cascade do |t|
    t.string "name"
  end
  create_table "notes", force: :cascade do |t|
    t.string "notable_type"
    t.integer "notable_id"
  end
end
"#;

const LABELLED: &str = r#"module Labelled
  extend ActiveSupport::Concern

  included do
    has_many :notes, as: :notable unless in?([Widget])
  end

  def label
    is_a?(Widget) ? "widget" : "other"
  end
end
"#;

fn emitted(path_suffix: &str) -> String {
    let tree: HashMap<PathBuf, Vec<u8>> = [
        ("config/routes.rb", "Rails.application.routes.draw do\nend\n"),
        ("db/schema.rb", SCHEMA),
        ("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n"),
        ("app/models/note.rb", "class Note < ApplicationRecord\n  belongs_to :notable, polymorphic: true\nend\n"),
        ("app/models/widget.rb", "class Widget < ApplicationRecord\n  include Labelled\nend\n"),
        ("app/models/concerns/labelled.rb", LABELLED),
    ]
    .into_iter()
    .map(|(p, c)| (PathBuf::from(p), c.as_bytes().to_vec()))
    .collect();
    let app = ingest_app_from_tree(tree).expect("ingest");
    let mut files = ruby::emit_lowered_models(&app);
    files.extend(ruby::emit_library(&app));
    let names: Vec<String> = files.iter().map(|f| f.path.display().to_string()).collect();
    files
        .into_iter()
        .find(|f| f.path.to_string_lossy().ends_with(path_suffix))
        .map(|f| f.content)
        .unwrap_or_else(|| panic!("no emitted file ending in {path_suffix}; got {names:?}"))
}

#[test]
fn a_dropped_included_block_does_not_make_the_concern_require_its_includer() {
    let concern = emitted("labelled.rb");
    assert!(concern.contains("module Labelled"), "{concern}");
    assert!(
        !concern.contains("require_relative") || !concern.contains("widget"),
        "the Concern requires its includer, a cycle:\n{concern}"
    );
    let widget = emitted("widget.rb");
    assert!(
        widget.contains("require_relative") && widget.contains("labelled"),
        "the includer must still require the Concern:\n{widget}"
    );
}
