//! ActiveSupport's `Hash#deep_transform_values`, `deep_transform_values!`,
//! `deep_transform_keys` and `deep_transform_keys!` (and the
//! `deep_symbolize_keys` built on them), on a typed Hash and on a
//! parameter or instance variable with no static type. No compiled
//! runtime reopens Hash, so each call goes through the shared
//! `ActiveSupport` helper with its block; any other receiver keeps its
//! own method, and nil raises NoMethodError, as in Rails.

#[path = "support/prerequisite.rs"]
mod prerequisite;
#[path = "support/emit_and_run.rs"]
mod emit_and_run;

use roundhouse::project::BuildTarget;

const SETTINGS: &str = r##"class WidgetSettings
  def self.replace_value!(settings, target, replacement)
    settings.deep_transform_values! do |value|
      value == target ? replacement : value
    end
  end

  def self.labelled(settings, prefix)
    settings.deep_transform_values { |value| "#{prefix}#{value}" }
  end

  def self.renamed(settings, suffix)
    settings.deep_transform_keys { |key| "#{key}#{suffix}" }
  end

  def self.renamed!(settings)
    settings.deep_transform_keys!(&:upcase)
  end

  def self.upcased(settings)
    settings.deep_transform_keys(&:upcase)
  end

  def self.succeeded(settings)
    settings.deep_transform_keys { |key| key.succ }
  end

  def self.upcased_while_empty!(settings)
    settings.deep_transform_keys! { |key| settings.empty? ? key.upcase : key }
  end

  def self.replacing_slot!(settings, items)
    settings.deep_transform_keys! do |key|
      items[0] = { "z" => 2 } if key == "b" && settings.empty?
      key.upcase
    end
  end

  def self.replacing_values!(settings, items)
    settings.deep_transform_values! do |value|
      items[0] = { "z" => 2 }
      value + 1
    end
  end

  def self.replacing_value_hash!(settings)
    settings.deep_transform_values! do |value|
      settings["a"] = { "z" => 2 }
      value + 1
    end
  end

  def self.dropping_value!(settings)
    settings.deep_transform_values! do |value|
      settings.delete("a") if value == 1
      value + 100
    end
  end

  def self.clearing_slot!(settings, items)
    settings.deep_transform_values! do |value|
      items.clear if value == 1
      value + 100
    end
  end

  def self.suffixed!(settings, seen)
    settings.deep_transform_keys! do |key|
      seen << key
      "#{key}_"
    end
  end

  def self.typed_values
    { size: 1, parts: [{ name: "gear", count: 2 }, [3, { deep: 4 }], "loose"] }.deep_transform_values { |value| value.to_s }
  end

  def self.typed_keys
    { size: 1, parts: [{ name: "gear" }, [{ deep: 4 }]] }.deep_transform_keys { |key| key.to_s.upcase }
  end

  def self.typed_symbolized
    { "size" => 1, "parts" => [{ "name" => "gear" }, { 3 => { "deep" => nil } }] }.deep_symbolize_keys
  end

  def initialize(settings)
    @settings = settings
  end

  def replace!(target, replacement)
    @settings.deep_transform_values! { |value| value == target ? replacement : value }
  end
end
"##;

const GADGET: &str = r#"class Gadget
  def deep_transform_values!
    "own values"
  end

  def deep_transform_keys
    "own keys"
  end
end
"#;

const CASES: &str = r##"
inner = { "mode" => "old", "list" => ["old", { "leaf" => "old" }, ["old"]] }
settings = { "top" => "old", "keep" => 1, "inner" => inner }
result = WidgetSettings.replace_value!(settings, "old", "new")
puts result.inspect
puts [result.equal?(settings), settings["inner"].equal?(inner), inner["list"][1]["leaf"]].inspect
source = { "a" => 1, "b" => [2, { "c" => 3 }] }
labelled = WidgetSettings.labelled(source, "n")
puts labelled.inspect
puts source.inspect
puts WidgetSettings.renamed({ "a" => { "b" => [{ "c" => 1 }] } }, "_x").inspect
keyed = { "a" => { "b" => [{ "c" => 1 }] } }
renamed = WidgetSettings.renamed!(keyed)
puts [renamed.inspect, renamed.equal?(keyed)].inspect
puts WidgetSettings.upcased({ "a" => 1, "A" => 2 }).inspect
puts WidgetSettings.succeeded({ "a" => 1, "b" => 2 }).inspect
puts WidgetSettings.succeeded({ "a" => { "a" => 1, "b" => 2 }, "b" => [{ "a" => 3, "b" => 4 }] }).inspect
puts WidgetSettings.renamed!({ "a" => 1, "A" => 2 }).inspect
child = { "x" => 1 }
shared = { "left" => child, "right" => [child] }
seen = []
puts WidgetSettings.suffixed!(shared, seen).inspect
puts [child.inspect, seen.inspect, shared["left_"].equal?(child)].inspect
lower = { "x" => 1 }
upper = { "y" => 2 }
puts [WidgetSettings.renamed!({ "a" => lower, "A" => upper }).inspect, upper.inspect].inspect
puts WidgetSettings.upcased_while_empty!({ "a" => { "b" => 1 } }).inspect
slot = [{ "b" => 1 }]
puts WidgetSettings.replacing_slot!({ "a" => slot }, slot).inspect
slot = [{ "b" => 1 }]
puts WidgetSettings.replacing_values!({ "a" => slot }, slot).inspect
puts WidgetSettings.replacing_value_hash!({ "a" => { "b" => 1 } }).inspect
puts WidgetSettings.dropping_value!({ "a" => { "b" => 1 } }).inspect
puts WidgetSettings.dropping_value!({ "a" => { "b" => 1 }, "k1" => 11, "k2" => 12, "k3" => 13, "k4" => 14, "k5" => 15, "k6" => 16, "k7" => 17, "k8" => 18 }).inspect
slot = [{ "b" => 1 }, 5]
puts WidgetSettings.clearing_slot!({ "a" => slot }, slot).inspect
puts WidgetSettings.typed_values.inspect
puts WidgetSettings.typed_keys.inspect
puts WidgetSettings.typed_symbolized.inspect
nested = { "x" => { "y" => "old" } }
puts WidgetSettings.new(nested).replace!("old", "fresh").inspect
puts nested.inspect
puts WidgetSettings.replace_value!(Gadget.new, "old", "new")
puts WidgetSettings.renamed(Gadget.new, "_x")
begin
  WidgetSettings.replace_value!(nil, "old", "new")
rescue NoMethodError => e
  puts e.message
end
"##;

const EXPECTED: &str = r#"{"top" => "new", "keep" => 1, "inner" => {"mode" => "new", "list" => ["new", {"leaf" => "new"}, ["new"]]}}
[true, true, "new"]
{"a" => "n1", "b" => ["n2", {"c" => "n3"}]}
{"a" => 1, "b" => [2, {"c" => 3}]}
{"a_x" => {"b_x" => [{"c_x" => 1}]}}
["{\"A\" => {\"B\" => [{\"C\" => 1}]}}", true]
{"A" => 2}
{"b" => 1, "c" => 2}
{"b" => {"b" => 1, "c" => 2}, "c" => [{"b" => 3, "c" => 4}]}
{"A" => 1}
{"left_" => {"x__" => 1}, "right_" => [{"x__" => 1}]}
["{\"x__\" => 1}", "[\"left\", \"x\", \"right\", \"x_\"]", true]
["{\"A\" => {\"X\" => 1}}", "{\"y\" => 2}"]
{"A" => {"B" => 1}}
{"A" => [{"B" => 1}]}
{"a" => [{"b" => 2}]}
{"a" => {"b" => 2}}
{}
{"k1" => 111, "k2" => 112, "k3" => 113, "k4" => 114, "k5" => 115, "k6" => 116, "k7" => 117, "k8" => 118}
{"a" => [{"b" => 101}]}
{size: "1", parts: [{name: "gear", count: "2"}, ["3", {deep: "4"}], "loose"]}
{"SIZE" => 1, "PARTS" => [{"NAME" => "gear"}, [{"DEEP" => 4}]]}
{size: 1, parts: [{name: "gear"}, {3 => {deep: nil}}]}
{"x" => {"y" => "fresh"}}
{"x" => {"y" => "fresh"}}
own values
own keys
undefined method 'deep_transform_values!' for nil
"#;

fn overlay() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/widget_settings.rb", SETTINGS)
        .write("app/models/gadget.rb", GADGET)
}

/// The receiver's keys that collide once transformed, Symbol and String
/// alike: the non-bang forms write each original entry into a new Hash,
/// the last write winning; the bang forms rename in place, one key at a
/// time. With them, the cases a native build cannot express: a block
/// answer of another class than the value it replaces (a value shared
/// by two parents, transformed twice), a block that raises partway,
/// frozen containers, and containers that contain themselves. Not in `CASES`: a natively built Hash keeps one
/// key class.
const RENAMES: &str = r#"class Renames
  def self.stringified(settings)
    settings.deep_transform_keys(&:to_s)
  end

  def self.stringified!(settings)
    settings.deep_transform_keys!(&:to_s)
  end

  def self.mapped(settings, renames)
    settings.deep_transform_keys { |key| renames[key] }
  end

  def self.mapped!(settings, renames)
    settings.deep_transform_keys! { |key| renames[key] }
  end

  def self.upcased(settings)
    settings.deep_transform_keys(&:upcase)
  end

  def self.upcased!(settings)
    settings.deep_transform_keys!(&:upcase)
  end

  def self.failing!(settings, failing)
    settings.deep_transform_keys! do |key|
      raise ArgumentError, key if key == failing
      key.upcase
    end
  end

  def self.boxed!(settings)
    settings.deep_transform_values! { |value| [value + 1] }
  end

  def self.stringified_values!(settings)
    settings.deep_transform_values!(&:to_s)
  end

  def self.stringified_values(settings)
    settings.deep_transform_values(&:to_s)
  end
end
"#;

const COLLISIONS: &str = r##"
# A walk that never ends must fail within this, not take the machine's memory.
Process.setrlimit(:AS, 2 * 1024 * 1024 * 1024)
renames = { a: :b, b: :c }
puts Renames.stringified({ a: 1, "a" => 2 }).inspect
puts Renames.mapped({ a: 1, b: 2 }, renames).inspect
puts Renames.stringified({ list: [{ a: 1, "a" => 2 }] }).inspect
puts Renames.stringified!({ a: 1, "a" => 2 }).inspect
puts Renames.mapped!({ a: 1, b: 2 }, renames).inspect
child = { "x" => 1 }
puts [Renames.boxed!({ "a" => child, "b" => [child] }).inspect, child.inspect].inspect
partial = { "a" => { "b" => 1 }, "c" => 2 }
begin
  Renames.failing!(partial, "b")
rescue ArgumentError => e
  puts [e.message, partial.inspect].inspect
end
[{ "a" => [{ "b" => 1 }].freeze }, { "a" => [].freeze }, { "a" => {}.freeze }].each do |frozen|
  begin
    puts Renames.upcased!(frozen).inspect
  rescue FrozenError => e
    puts [e.message, frozen.inspect].inspect
  end
end
puts Renames.upcased({ "a" => [{ "b" => 1 }].freeze }).inspect
[{ "a" => [1].freeze }, { "a" => [].freeze }, { "a" => {}.freeze }, {}.freeze].each do |frozen|
  begin
    puts Renames.stringified_values!(frozen).inspect
  rescue FrozenError => e
    puts e.message
  end
end
cycles = [
  -> { h = { "x" => 1 }; h["self"] = h; h },
  -> { a = []; a << a; { "a" => a } },
  -> { a = []; a << { "k" => a }; { "a" => a } }
]
%i[stringified_values! stringified_values upcased! upcased].each do |name|
  cycles.each do |make|
    settings = make.call
    begin
      puts "#{name} #{Renames.public_send(name, settings).keys.inspect}"
    rescue SystemStackError => e
      puts "#{name} #{e.message} #{settings.keys.inspect}"
    end
  end
end
"##;

const COLLISIONS_EXPECTED: &str = r#"{"a" => 2}
{b: 1, c: 2}
{"list" => [{"a" => 2}]}
{"a" => 1}
{c: 1}
["{\"a\" => {\"x\" => [[3]]}, \"b\" => [{\"x\" => [[3]]}]}", "{\"x\" => [[3]]}"]
["b", "{\"c\" => 2}"]
["can't modify frozen Array: [{\"b\" => 1}]", "{}"]
["can't modify frozen Array: []", "{}"]
{"A" => {}}
{"A" => [{"B" => 1}]}
can't modify frozen Array: [1]
can't modify frozen Array: []
can't modify frozen Hash: {}
can't modify frozen Hash: {}
stringified_values! stack level too deep ["x", "self"]
stringified_values! stack level too deep ["a"]
stringified_values! stack level too deep ["a"]
stringified_values stack level too deep ["x", "self"]
stringified_values stack level too deep ["a"]
stringified_values stack level too deep ["a"]
upcased! ["X", "SELF"]
upcased! stack level too deep []
upcased! ["A"]
upcased stack level too deep ["x", "self"]
upcased stack level too deep ["a"]
upcased stack level too deep ["a"]
"#;

/// `cases` run against ActiveSupport itself, or None when it is not installed.
fn rails_output(sources: &str, cases: &str) -> Option<String> {
    let oracle = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/rails_oracle.rb");
    let script = format!(
        "require {oracle:?}\n\
         unless RailsOracle.available?(\"activesupport\")\n\
           warn \"skipping: #{{RailsOracle.label}} activesupport is not installed\"\n\
           exit 77\n\
         end\n\
         RailsOracle.activate(\"activesupport\")\n\
         require 'active_support/core_ext/hash/keys'\n\
         require 'active_support/core_ext/hash/deep_transform_values'\n{sources}\n{cases}"
    );
    let output = std::process::Command::new("ruby").args(["-e", &script]).output().expect("Rails oracle");
    if output.status.code() == Some(77) {
        prerequisite::missing(String::from_utf8_lossy(&output.stderr).trim());
        return None;
    }
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn rails_deep_transform_oracle() {
    if let Some(stdout) = rails_output(&format!("{SETTINGS}\n{GADGET}"), CASES) {
        assert_eq!(stdout, EXPECTED);
    }
}

#[test]
fn rails_key_collision_oracle() {
    if let Some(stdout) = rails_output(RENAMES, COLLISIONS) {
        assert_eq!(stdout, COLLISIONS_EXPECTED);
    }
}

#[test]
fn emitted_key_collisions_match_rails() {
    let run = emit_and_run::empty_app().write("app/models/renames.rb", RENAMES).run_ruby(COLLISIONS);
    run.assert_passes();
    assert_eq!(run.stdout, COLLISIONS_EXPECTED);
}

#[test]
fn emitted_deep_transforms_match_rails() {
    let run = overlay().run_ruby(CASES);
    run.assert_passes();
    assert_eq!(run.stdout, EXPECTED);
    let source = std::fs::read_to_string(run.emitted.join("app/models/widget_settings.rb")).unwrap();
    let source = source.split_whitespace().collect::<Vec<_>>().join(" ");
    for lowered in [
        "if ::Hash === settings && settings.instance_of?(::Hash) ActiveSupport.deep_transform_values!(settings) do |value|",
        "else settings.deep_transform_values! do |value|",
        "ActiveSupport.deep_transform_values(settings) { |value|",
        "ActiveSupport.deep_transform_keys(settings) { |key|",
        "ActiveSupport.deep_transform_keys!(settings)",
        "if ::Hash === @settings && @settings.instance_of?(::Hash) ActiveSupport.deep_transform_values!(@settings)",
        "ActiveSupport.deep_transform_values({ size: 1,",
        "ActiveSupport.deep_transform_keys({ size: 1,",
        "ActiveSupport.deep_symbolize_keys({ \"size\" => 1,",
    ] {
        assert!(source.contains(lowered), "{lowered}\n{source}");
    }
}

/// The helpers model a call with a block; a call without one, or on a
/// receiver read more than once by a guard, keeps the call as written.
#[test]
fn other_forms_keep_their_calls() {
    let source = r#"class OtherTransforms
  def self.blockless(settings)
    settings.deep_transform_values!
  end

  def self.computed(source)
    source.fields.deep_transform_values { |value| value }
  end
end
"#;
    let (tree, errors) = emit_and_run::empty_app().write("app/models/other_transforms.rb", source).emit(BuildTarget::Ruby);
    assert!(errors.is_empty(), "{errors:?}");
    let emitted = std::fs::read_to_string(tree.join("app/models/other_transforms.rb")).unwrap();
    assert!(!emitted.contains("ActiveSupport."), "{emitted}");
    for kept in ["settings.deep_transform_values!", "source.fields.deep_transform_values { |value|"] {
        assert!(emitted.contains(kept), "{kept}\n{emitted}");
    }
}

/// The guard calls helpers only the Ruby family and Spinel ship, so a
/// target without them keeps the untyped call as written.
#[test]
fn targets_without_the_helpers_keep_the_untyped_call() {
    let (tree, _) = overlay().emit(BuildTarget::Typescript);
    let emitted = std::fs::read_to_string(tree.join("app/models/widget_settings.ts")).unwrap();
    assert!(!emitted.contains("instance_of"), "{emitted}");
}

/// Only the probe and the runtime file it calls, built with the
/// generated signatures as emitted.
#[test]
#[ignore = "requires the Spinel toolchain"]
fn native_deep_transforms_match_rails_with_generated_signatures() {
    let (tree, errors) = overlay().emit(BuildTarget::Spinel);
    assert!(errors.is_empty(), "{errors:?}");
    let mut models: Vec<String> = std::fs::read_dir(tree.join("app/models"))
        .unwrap()
        .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".rb").map(str::to_string))
        .collect();
    models.sort();
    let requires: String = models.iter().map(|m| format!("require_relative \"app/models/{m}\"\n")).collect();
    std::fs::write(tree.join("contract.rb"), format!("require_relative \"runtime/active_support_ext\"\n{requires}{CASES}"))
        .unwrap();
    let spinel = std::env::var("SPINEL").unwrap_or_else(|_| "spinel".into());
    for signatures in ["app/models", "."] {
        let built = std::process::Command::new(&spinel)
            .args(["--strict-require", "--rbs", signatures, "contract.rb", "-o", "contract"])
            .current_dir(&tree)
            .output()
            .unwrap();
        assert!(built.status.success(), "--rbs {signatures}: {}", String::from_utf8_lossy(&built.stderr));
        let run = std::process::Command::new(tree.join("contract")).current_dir(&tree).output().unwrap();
        assert!(run.status.success(), "--rbs {signatures}: {}", String::from_utf8_lossy(&run.stderr));
        assert_eq!(String::from_utf8_lossy(&run.stdout), EXPECTED, "--rbs {signatures}");
    }
}
