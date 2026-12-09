//! A model's class body calls a setter macro that its abstract base
//! defines, or gets from one concern's `class_methods`:
//!
//! ```ruby
//! def token_prefix(value = nil)
//!   @token_prefix = value if value
//!   @token_prefix || model_name.singular
//! end
//! ```
//!
//! Called with one Symbol, Integer, `true` or String literal, the call only
//! stores it in the ivar of the macro's own name, so the Ruby family replays
//! it where the source has it, the String frozen where its file freezes
//! literals. Everything else keeps main's report: another argument, another
//! definition of the macro in reach, a hook or prepend that could wrap it,
//! state Active Record reads itself. Targets that carry no class body report
//! the call as main does. The expected values are Rails 8.1.4's answers
//! (`rails_answers_the_replayed_macros`).

#[path = "support/emit_and_run.rs"]
mod emit_and_run;
#[path = "support/prerequisite.rs"]
mod prerequisite;

use roundhouse::project::BuildTarget;

const SCHEMA: &str = r#"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "posts", force: :cascade do |t|
    t.string "title"
    t.integer "status"
  end
  create_table "notes", force: :cascade do |t|
    t.string "title"
  end
  create_table "drafts", force: :cascade do |t|
    t.string "title"
  end
  create_table "shouts", force: :cascade do |t|
    t.string "title"
  end
  create_table "archived_posts", force: :cascade do |t|
    t.string "title"
  end
end
"#;

const TOKEN_PREFIXED: &str = r#"module TokenPrefixed
  extend ActiveSupport::Concern

  class_methods do
    def token_prefix(value = nil)
      @token_prefix = value if value
      @token_prefix || model_name.singular
    end
  end
end
"#;

const APPLICATION_RECORD: &str = r#"class ApplicationRecord < ActiveRecord::Base
  primary_abstract_class
  include TokenPrefixed

  def self.label_prefix(value = nil)
    @label_prefix = value if value
    @label_prefix || model_name.plural
  end

  def self.plain_prefix(value = nil)
    value ? @plain_prefix = value : @plain_prefix
  end
end
"#;

/// The macro from the base (`label_prefix`) and from its concern
/// (`token_prefix`), with a String in a file that freezes its literals, a
/// Symbol and an Integer; the `self.` spelling; a model that never calls
/// them; a model that defines its own macro before calling it, and a
/// value-only macro main already replays (`plain_prefix`).
const MODELS: &[(&str, &str)] = &[
    (
        "app/models/post.rb",
        "# frozen_string_literal: true\n\nclass Post < ApplicationRecord\n  token_prefix \"pst\"\n  label_prefix :entries\n  plain_prefix \"pp\"\nend\n",
    ),
    ("app/models/note.rb", "class Note < ApplicationRecord\nend\n"),
    ("app/models/draft.rb", "class Draft < ApplicationRecord\n  self.token_prefix 7\nend\n"),
    (
        "app/models/shout.rb",
        "class Shout < ApplicationRecord\n  def self.token_prefix(value = nil)\n    @token_prefix = value.upcase if value\n    @token_prefix || \"shout\"\n  end\n\n  token_prefix \"sh\"\nend\n",
    ),
];

const SCRIPT: &str = r#"puts [Post.token_prefix, Note.token_prefix, Draft.token_prefix, Shout.token_prefix].inspect
puts [Post.label_prefix, Note.label_prefix, Draft.label_prefix, Post.plain_prefix].inspect
puts [Post.token_prefix.frozen?, Post.token_prefix.encoding.name].inspect
"#;

const EXPECTED: &str = "[\"pst\", \"note\", 7, \"SH\"]\n[:entries, \"notes\", \"drafts\", \"pp\"]\n[true, \"UTF-8\"]\n";

/// The emitted class body's calls of `name`, trimmed: `name "pst"`,
/// `self.name("pst")`, a bare `name`; not a `def`.
fn calls<'a>(source: &'a str, name: &str) -> Vec<&'a str> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| {
            let call = line.strip_prefix("self.").unwrap_or(line);
            call.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '(']))
        })
        .collect()
}

fn app() -> emit_and_run::Overlay {
    MODELS.iter().fold(
        emit_and_run::empty_app()
            .write("db/schema.rb", SCHEMA)
            .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
            .write("app/models/concerns/token_prefixed.rb", TOKEN_PREFIXED)
            .write("app/models/application_record.rb", APPLICATION_RECORD),
        |overlay, (path, source)| overlay.write(path, source),
    )
}

#[test]
fn a_setter_macro_from_the_base_or_its_concern_replays_in_each_model() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert_eq!(run.stdout, EXPECTED, "{}", run.stderr);
}

/// The Spinel tree makes each call in the model's own body, the frozen
/// file's String frozen; Python, which carries no class body, reports the
/// setter calls as main does and stays silent on the value-only one; Roda
/// notes the call it doesn't carry with its literal as written, as main does.
#[test]
fn spinel_replays_the_call_and_python_reports_it_as_main() {
    let (tree, errors) = app().emit(BuildTarget::Spinel);
    assert!(errors.is_empty(), "{errors:#?}");
    let post = std::fs::read_to_string(tree.join("app/models/post.rb")).unwrap();
    assert!(matches!(calls(&post, "token_prefix")[..], [call] if call.contains("\"pst\".freeze")), "{post}");
    assert!(matches!(calls(&post, "label_prefix")[..], [call] if call.contains(":entries")), "{post}");
    let draft = std::fs::read_to_string(tree.join("app/models/draft.rb")).unwrap();
    assert!(matches!(calls(&draft, "token_prefix")[..], [call] if call.contains('7')), "{draft}");
    let (_, errors) = app().emit(BuildTarget::Python);
    for (name, model) in [("token_prefix", "Post"), ("label_prefix", "Post"), ("token_prefix", "Draft")] {
        let report = format!("{name} not supported (all targets): `{name}` in the body of `{model}` is not modelled");
        assert!(errors.iter().any(|e| e.contains(&report)), "{report}: {errors:#?}");
    }
    assert!(!errors.iter().any(|e| e.contains("plain_prefix")), "{errors:#?}");
    let (tree, _) = app().emit(BuildTarget::Roda);
    let post = std::fs::read_to_string(tree.join("models/post.rb")).unwrap();
    assert!(post.contains("token_prefix \"pst\"") && !post.contains(".freeze"), "{post}");
}

const TWO_CONCERNS_A: &str = "module PrefixA\n  extend ActiveSupport::Concern\n\n  class_methods do\n    def token_prefix(value = nil)\n      @token_prefix = value if value\n      @token_prefix || model_name.singular\n    end\n  end\nend\n";
const TWO_CONCERNS_B: &str = "module PrefixB\n  extend ActiveSupport::Concern\n\n  class_methods do\n    def token_prefix(value = nil)\n      @token_prefix = value.upcase if value\n      @token_prefix || model_name.singular\n    end\n  end\nend\n";

/// Each form the replay can't prove keeps main's report on Spinel, and the
/// emitted model makes no call: an argument that is absent, `nil`, `false`,
/// a constant, computed, a Float or a second one; a String in a file of
/// another encoding; a macro that answers another ivar than it stores, that
/// stores the table name, or that is class state Active Record reads; two
/// concerns defining the macro, in either order; a prepend on the base's
/// singleton class; a keyword-only macro; an intermediate base; a module the
/// model extends or includes; a model opened twice.
#[test]
fn unproven_forms_keep_the_report() {
    let base = |extra: &str| APPLICATION_RECORD.replace("  include TokenPrefixed\n", extra);
    let post = |body: &str| format!("class Post < ApplicationRecord\n{body}end\n");
    let setter = |name: &str, ivar: &str| format!("  def self.{name}(value = nil)\n    @{ivar} = value if value\n    @{ivar} || model_name.singular\n  end\n");
    let loud = "module Loud\n  def token_prefix(value = nil)\n    super(value&.upcase)\n  end\nend\n";
    let keyword = TOKEN_PREFIXED.replace("token_prefix(value = nil)", "token_prefix(value: nil)");
    let cases: Vec<(&str, String, Vec<(&str, String)>)> = vec![
        ("token_prefix", post("  token_prefix\n"), vec![]),
        ("token_prefix", post("  token_prefix nil\n"), vec![]),
        ("token_prefix", post("  token_prefix false\n"), vec![]),
        ("token_prefix", post("  PREFIX = \"pst\"\n  token_prefix PREFIX\n"), vec![]),
        ("token_prefix", post("  token_prefix \"p\" + \"st\"\n"), vec![]),
        ("token_prefix", post("  token_prefix 1e400\n"), vec![]),
        ("token_prefix", post("  token_prefix 1.5\n"), vec![]),
        ("token_prefix", post("  token_prefix \"pst\", \"p\"\n"), vec![]),
        ("token_prefix", format!("# encoding: US-ASCII\n{}", post("  token_prefix \"pst\"\n")), vec![]),
        ("badge_prefix", post("  badge_prefix \"pst\"\n"), vec![("app/models/application_record.rb", base(&format!("  include TokenPrefixed\n{}", setter("badge_prefix", "other_prefix"))))]),
        ("storage_table", post("  storage_table \"archived_posts\"\n"), vec![("app/models/application_record.rb", base(&format!("  include TokenPrefixed\n{}", setter("storage_table", "table_name"))))]),
        ("locking_column", post("  locking_column \"lock\"\n"), vec![("app/models/application_record.rb", base(&format!("  include TokenPrefixed\n{}", setter("locking_column", "locking_column"))))]),
        ("token_prefix", post("  token_prefix \"pst\"\n"), vec![
            ("app/models/application_record.rb", base("  include PrefixA\n  include PrefixB\n")),
            ("app/models/concerns/prefix_a.rb", TWO_CONCERNS_A.to_string()),
            ("app/models/concerns/prefix_b.rb", TWO_CONCERNS_B.to_string()),
        ]),
        ("token_prefix", post("  token_prefix \"pst\"\n"), vec![
            ("app/models/application_record.rb", base("  include PrefixB\n  include PrefixA\n")),
            ("app/models/concerns/prefix_a.rb", TWO_CONCERNS_A.to_string()),
            ("app/models/concerns/prefix_b.rb", TWO_CONCERNS_B.to_string()),
        ]),
        ("token_prefix", post("  token_prefix \"pst\"\n"), vec![
            ("app/models/application_record.rb", base("  include TokenPrefixed\n  singleton_class.prepend Loud\n")),
            ("app/models/concerns/loud.rb", loud.to_string()),
        ]),
        ("token_prefix", post("  token_prefix \"pst\"\n"), vec![("app/models/concerns/token_prefixed.rb", keyword)]),
        ("token_prefix", "class Post < Middle\n  token_prefix \"pst\"\nend\n".to_string(), vec![("app/models/middle.rb", "class Middle < ApplicationRecord\n  self.abstract_class = true\nend\n".to_string())]),
        ("token_prefix", post("  extend Loud\n  token_prefix \"pst\"\n"), vec![("app/models/concerns/loud.rb", loud.to_string())]),
        ("token_prefix", post("  include Loud\n  token_prefix \"pst\"\n"), vec![("app/models/concerns/loud.rb", loud.to_string())]),
        ("token_prefix", post("  token_prefix \"pst\"\n"), vec![("app/models/post_extra.rb", "class Post < ApplicationRecord\n  def self.extra = 1\nend\n".to_string())]),
    ];
    for (name, source, extra) in cases {
        let overlay = extra.iter().fold(app().write("app/models/post.rb", &source), |o, (path, text)| o.write(path, text));
        let (tree, errors) = overlay.emit(BuildTarget::Spinel);
        let report = format!("`{name}` in the body of `Post` is not modelled");
        assert!(errors.iter().any(|e| e.contains(&report)), "{source}{extra:?}: {errors:#?}");
        let emitted = std::fs::read_to_string(tree.join("app/models/post.rb")).unwrap();
        assert!(calls(&emitted, name).is_empty(), "{source}{extra:?}: {emitted}");
    }
}

const SETTER_BASE: &str = "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\n  def self.token_prefix(value = nil)\n    @token_prefix = value if value\n    @token_prefix || model_name.singular\n  end\nend\n";
const DECORATION: &str = "module PrefixDecoration\n  def token_prefix(value = nil)\n    super(value&.upcase)\n  end\nend\n";

/// A review program: its files over the schema and routes above.
fn program(files: &[(&str, String)]) -> emit_and_run::Overlay {
    files.iter().fold(
        emit_and_run::empty_app().write("db/schema.rb", SCHEMA).write("config/routes.rb", "Rails.application.routes.draw do\nend\n"),
        |overlay, (path, source)| overlay.write(path, source),
    )
}

/// The second review's programs. Two that main accepts keep main's answer:
/// a concern's own singleton method never reaches its includer, and
/// `attribute` stays the declaration main reads (Rails prints `:unset` for
/// the first; for the second, `:title` where main prints `nil`). Every other
/// one keeps main's report and makes no call: a helper on a module's
/// singleton class; a prepend on the base's singleton class after its body,
/// in an initializer, or from an `inherited` hook; the name declared again in
/// the model (a scope, before or after the call; an enum value); a String
/// whose frozen state isn't certain (a byte-order mark, the directive in
/// prose, two directives in either order); a file that names a coding; text
/// that isn't plain;
/// an explicitly mutable String (`+"pst"`) and an interpolated one, which
/// aren't bare literals.
#[test]
fn review_programs_keep_main_or_rails() {
    let tracked = |name: &str| format!("module TrackedFields\n  extend ActiveSupport::Concern\n\n  class << self\n    def {name}(value = nil)\n      @{name} = value if value\n      @{name} || name.downcase\n    end\n  end\nend\n");
    let tracked_base = |name: &str| format!("class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\n  include TrackedFields\n\n  def self.tracked_field\n    @{name} || :unset\n  end\nend\n");
    let own_attribute = "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\n  def self.attribute(value = nil)\n    @attribute = value if value\n    @attribute || model_name.singular\n  end\nend\n";
    let accepted: [(Vec<(&str, String)>, &str, &str); 2] = [
        (vec![("app/models/application_record.rb", tracked_base("attribute")), ("app/models/concerns/tracked_fields.rb", tracked("attribute")),
              ("app/models/post.rb", "class Post < ApplicationRecord\n  attribute :title\nend\n".into())], "p Post.tracked_field\n", ":unset\n"),
        (vec![("app/models/application_record.rb", own_attribute.into()), ("app/models/post.rb", "class Post < ApplicationRecord\n  attribute :title\nend\n".into())],
         "p Post.instance_variable_get(:@attribute)\n", "nil\n"),
    ];
    for (files, script, expected) in accepted {
        let run = program(&files).run_ruby(script);
        run.assert_passes();
        assert_eq!(run.stdout, expected, "{files:?}");
    }
    let post = |body: &str| format!("class Post < ApplicationRecord\n{body}end\n");
    let base_with = |extra: &str| SETTER_BASE.replace("end\nend\n", &format!("end\n{extra}end\n"));
    let refused: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("store", vec![("app/models/application_record.rb", tracked_base("store")), ("app/models/concerns/tracked_fields.rb", tracked("store")), ("app/models/post.rb", post("  store :title\n"))]),
        ("human_attribute_name", vec![("app/models/application_record.rb", tracked_base("human_attribute_name")), ("app/models/concerns/tracked_fields.rb", tracked("human_attribute_name")), ("app/models/post.rb", post("  human_attribute_name :title\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\n  include TokenPrefixed\nend\n".into()),
            ("app/models/concerns/token_prefixed.rb", "module TokenPrefixed\n  extend ActiveSupport::Concern\n  class << self\n    def token_prefix(value = nil)\n      @token_prefix = value if value\n      @token_prefix || model_name.singular\n    end\n  end\nend\n".into()),
            ("app/models/post.rb", post("  self.token_prefix(\"pst\")\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", format!("{SETTER_BASE}\nApplicationRecord.singleton_class.prepend PrefixDecoration\n")), ("app/models/concerns/prefix_decoration.rb", DECORATION.into()), ("app/models/post.rb", post("  token_prefix \"pst\"\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/concerns/prefix_decoration.rb", DECORATION.into()), ("app/models/post.rb", post("  token_prefix \"pst\"\n")),
            ("config/initializers/configure_prefix.rb", "Rails.application.config.to_prepare do\n  ApplicationRecord.singleton_class.prepend PrefixDecoration\nend\n".into())]),
        ("token_prefix", vec![("app/models/application_record.rb", base_with("  def self.inherited(subclass)\n    super\n    subclass.singleton_class.prepend PrefixDecoration\n  end\n")), ("app/models/concerns/prefix_decoration.rb", DECORATION.into()), ("app/models/post.rb", post("  token_prefix \"pst\"\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", base_with("  def self.saved_prefix = @token_prefix\n")), ("app/models/post.rb", post("  scope :token_prefix, ->(v) { where(title: v) }\n  token_prefix \"pst\"\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", base_with("  def self.saved_prefix = @token_prefix\n")), ("app/models/post.rb", post("  token_prefix \"pst\"\n  scope :token_prefix, ->(v) { all }\n"))]),
        ("active", vec![("app/models/application_record.rb", SETTER_BASE.replace("token_prefix", "active")), ("app/models/post.rb", post("  active \"yes\"\n  enum :status, { active: 1, inactive: 2 }\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", format!("\u{feff}# frozen_string_literal: true\n{}", post("  token_prefix \"pst\"\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", format!("# Enable frozen_string_literal: true once callers stop modifying prefixes.\n{}", post("  token_prefix \"pst\"\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", format!("# frozen_string_literal: false\n# frozen_string_literal: true\n{}", post("  token_prefix \"pst\"\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", format!("# frozen_string_literal: true\n# frozen_string_literal: false\n{}", post("  token_prefix \"pst\"\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", format!("# encoding: US-ASCII (converted from UTF-8)\n{}", post("  token_prefix \"pst\"\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", format!("# encoding: ASCII-8BIT\n{}", post("  token_prefix :\"caf\\xe9\"\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", post("  token_prefix \"p\\0001\"\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", post("  token_prefix :\"$$name\"\n"))]),
        ("token_prefix", vec![("app/models/application_record.rb", base_with("  def self.saved_prefix = @token_prefix\n")), ("app/models/post.rb", format!("# frozen_string_literal: true\n{}", post("  token_prefix(+\"pst\")\n")))]),
        ("token_prefix", vec![("app/models/application_record.rb", SETTER_BASE.into()), ("app/models/post.rb", post("  token_prefix \"pst#{1}\"\n"))]),
    ];
    for (name, files) in refused {
        let (tree, errors) = program(&files).emit(BuildTarget::Spinel);
        let report = format!("`{name}` in the body of `Post` is not modelled");
        assert!(errors.iter().any(|e| e.contains(&report)), "{files:?}: {errors:#?}");
        let emitted = std::fs::read_to_string(tree.join("app/models/post.rb")).unwrap();
        assert!(calls(&emitted, name).is_empty(), "{files:?}: {emitted}");
    }
}

/// The expected values above are Rails' answers: the same concern, base and
/// models, each loaded from its own file so its magic comments hold, and the
/// same script, on Active Record 8.1.4 (the macros read no table, so no
/// database is connected).
#[test]
fn rails_answers_the_replayed_macros() {
    let helper = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/rails_oracle.rb");
    let dir = std::env::temp_dir().join(format!("inherited-setter-macro-oracle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = vec![("token_prefixed.rb", TOKEN_PREFIXED), ("application_record.rb", APPLICATION_RECORD)];
    files.extend(MODELS.iter().map(|(path, source)| (path.rsplit('/').next().unwrap(), *source)));
    for (name, source) in &files {
        std::fs::write(dir.join(name), source).unwrap();
    }
    let order: Vec<String> = files.iter().map(|(name, _)| format!("{name:?}")).collect();
    let script = format!(
        r#"require {helper:?}
unless RailsOracle.available?("activerecord")
  warn "skipping the setter-macro oracle: #{{RailsOracle.label}} needs activerecord"
  exit 77
end
RailsOracle.activate("activerecord")
require "active_record"
[{}].each {{ |file| load File.join(ARGV[0], file) }}
{SCRIPT}"#,
        order.join(", ")
    );
    let output = std::process::Command::new("ruby").args(["-e", &script, dir.to_str().unwrap()]).output().expect("Rails oracle");
    let _ = std::fs::remove_dir_all(&dir);
    if output.status.code() == Some(77) {
        prerequisite::missing(String::from_utf8_lossy(&output.stderr).trim());
        return;
    }
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8_lossy(&output.stdout), EXPECTED);
}
