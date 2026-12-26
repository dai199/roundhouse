use super::account_errors_app::{app, SCRIPT};

#[test]
fn errors_are_written_and_a_password_cleared_as_rails_does() {
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("account passed"), "{}", run.stdout);
}

/// A Go map has keys of one type, and JSON names them all by a String.
#[test]
fn a_hash_of_errors_with_keys_of_two_types_is_written() {
    let mixed = r##"class Mixed
  include ActiveModel::Model
  attr_accessor :name
  validates :name, presence: true

  def self.written
    mixed = new
    mixed.valid?
    { 1 => "one", "errors" => mixed.errors }.to_json
  end
end
"##;
    let (tree, errors) = app().write("app/models/mixed.rb", mixed).emit(roundhouse::project::BuildTarget::Go);
    // What Go lacks of the app's other files.
    let others = ["Raise not supported", "class `OwnErrors` is not emitted"];
    let own: Vec<_> = errors.iter().filter(|e| !others.iter().any(|o| e.contains(o))).collect();
    assert!(own.is_empty(), "{own:#?}");
    let go = walk(&tree).into_iter().find(|text| text.contains("\"one\"")).expect("the Go of Mixed.written");
    let line = go.lines().find(|l| l.contains("\"one\"")).unwrap();
    assert!(line.contains(r#"map[string]interface{}{"1": "one", "errors": "#), "{line}");

    let script = "raise Mixed.written unless Mixed.written == \"{\\\"1\\\":\\\"one\\\",\\\"errors\\\":{\\\"name\\\":[\\\"can't be blank\\\"]}}\"\n";
    app().write("app/models/mixed.rb", mixed).run_ruby(script).assert_passes();
}

fn walk(dir: &std::path::Path) -> Vec<String> {
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            texts.extend(walk(&path));
        } else if path.extension().is_some_and(|e| e == "go") {
            texts.push(std::fs::read_to_string(&path).unwrap());
        }
    }
    texts
}
