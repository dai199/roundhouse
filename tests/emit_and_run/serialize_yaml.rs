//! `serialize :col, coder: YAML` (Rails' `YAMLColumn`, which Rails 7.1+ apps write for the implicit coder older Rails
//! gave them) and `type: Array`/`type: Hash` over YAML or JSON (Rails' `ColumnSerializer` with an object class): NULL
//! reads a new Array or Hash, an empty one is written NULL, a value of another class raises
//! `SerializationTypeMismatch`, and stored text that is not a YAML document reads as itself. Each was reported
//! unsupported. `WANT` is Rails 8.1.4's answer to `SCRIPT` over the same schema and model.

use super::emit_and_run;

const APPLICATION_RECORD: &str = "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n";

const SCHEMA: &str = r#"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "posts", force: :cascade do |t|
    t.text "options"
    t.text "meta"
    t.text "plain"
    t.string "jarr"
    t.text "jhash"
  end
end
"#;

const POST: &str = r#"class Post < ApplicationRecord
  serialize :options, type: Array, coder: YAML
  serialize :meta, type: ::Hash, coder: ::YAML
  serialize :plain, coder: Psych
  serialize :jarr, type: Array, coder: JSON
  serialize :jhash, type: Hash, coder: JSON

  def tags = options.map(&:to_s)
end
"#;

const SCRIPT: &str = r#"def raw(id, c)
  ActiveRecord::Base.connection.select_value("select #{c} from posts where id = #{id}")
end
got = []
p0 = Post.new
got << p0.options << p0.meta << p0.plain << p0.jarr << p0.jhash
p0.save!
got << raw(p0.id, "options") << raw(p0.id, "meta") << raw(p0.id, "plain") << raw(p0.id, "jarr") << raw(p0.id, "jhash")
p1 = Post.create!(options: ["sage", :x], meta: {"a" => 1}, plain: "str", jarr: [1, "x"], jhash: {"k" => [2]})
got << raw(p1.id, "options") << raw(p1.id, "meta") << raw(p1.id, "plain") << raw(p1.id, "jarr") << raw(p1.id, "jhash")
r = Post.find(p1.id)
got << r.options.dup << r.meta << r.plain << r.jarr << r.jhash
r.options << "more"
r.save!
got << raw(p1.id, "options")
r.update!(options: [])
got << raw(p1.id, "options")
ActiveRecord::Base.connection.execute("update posts set plain = 'not yaml' where id = #{p1.id}")
got << Post.find(p1.id).plain
b = Post.new
begin
  b.options = "x"
  got << :assigned
rescue ActiveRecord::SerializationTypeMismatch
  got << :mismatch
end
begin
  b.jhash = [1]
  got << :assigned
rescue ActiveRecord::SerializationTypeMismatch
  got << :mismatch
end
ActiveRecord::Base.connection.execute("update posts set options = '--- foo' where id = #{p1.id}")
begin
  got << Post.find(p1.id).options
rescue ActiveRecord::SerializationTypeMismatch
  got << :mismatch
end
got << Post.where(plain: "str").count
got << Post.new(options: [:a, "b"]).tags
"#;

const WANT: &str = r#"[[], {}, nil, [], {}, nil, nil, nil, nil, nil, "---\n- sage\n- :x\n", "---\na: 1\n", "--- str\n", "[1,\"x\"]", "{\"k\":[2]}", ["sage", :x], {"a" => 1}, "str", [1, "x"], {"k" => [2]}, "---\n- sage\n- :x\n- more\n", nil, "not yaml", :mismatch, :mismatch, :mismatch, 0, ["a", "b"]]"#;

fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", APPLICATION_RECORD)
        .write("db/schema.rb", SCHEMA)
        .write("app/models/post.rb", POST)
}

fn checked(script: &str) -> String {
    format!("{script}raise \"got: #{{got.inspect}}\" unless got.inspect == {WANT:?}\nputs \"serialize yaml passed\"\n")
}

#[test]
fn a_yaml_or_typed_serialize_reads_and_writes_as_rails_does() {
    app().run_ruby(&checked(SCRIPT)).assert_passes();
}

#[test]
#[ignore = "requires the Spinel toolchain"]
fn a_yaml_or_typed_serialize_reads_and_writes_as_rails_does_on_spinel() {
    app().run_spinel_with_db(&checked(SCRIPT)).assert_passes();
}

/// A target without the Ruby family's runtime refuses each declaration rather than read the column's stored text.
#[test]
fn a_strict_target_refuses_a_yaml_or_typed_serialize() {
    let (_tree, errors) = app().emit(roundhouse::project::BuildTarget::Typescript);
    for col in ["options", "meta", "plain", "jarr", "jhash"] {
        assert!(errors.iter().any(|e| e.contains(&format!("`serialize :{col}`"))), "{col}: {errors:?}");
    }
}

/// What these coders do not model stays reported: a `type:` other than Array or Hash, a `type:` over an app's coder, a
/// `default:` over a stdlib coder, and a bare positional `YAML`.
#[test]
fn an_unmodelled_yaml_or_typed_serialize_stays_reported() {
    for decl in [
        "serialize :options, type: OpenStruct, coder: YAML",
        "serialize :options, type: Array, coder: Args",
        "serialize :options, coder: YAML, default: []",
        "serialize :options, type: Array, coder: JSON, default: [1]",
        "serialize :options, YAML",
    ] {
        let errors = emit_and_run::empty_app()
            .write("app/models/application_record.rb", APPLICATION_RECORD)
            .write("db/schema.rb", SCHEMA)
            .write("app/models/args.rb", "class Args\n  def self.load(data) = data\n\n  def self.dump(data) = data\nend\n")
            .write("app/models/post.rb", &format!("class Post < ApplicationRecord\n  {decl}\nend\n"))
            .check_errors();
        assert!(errors.iter().any(|e| e.contains("serialize")), "{decl}: {errors:?}");
    }
}
