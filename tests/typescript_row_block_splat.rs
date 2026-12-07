//! A block that takes several parameters over an Array of rows takes each
//! row apart, as Ruby does: `[["a", "b"]].map { |field, other| field + "!" }`
//! is `["a!"]` (CRuby 4.0.7). JS hands the callback the whole row, so the
//! TypeScript emit wrote `(field, other) => field + "!"` and answered
//! `["a,b!"]`, with nothing reported. The arrow now destructures the row.

#[path = "support/emit_and_run.rs"]
mod emit_and_run;

use roundhouse::project::BuildTarget;

const ROWS: &str = r#"class RowBlocks
  def self.mapped
    [["a", "b"]].map { |field, other| field + "!" }
  end

  def self.eached
    out = []
    [["a", "b"]].each { |field, other| out << field + other }
    out
  end

  def self.whole
    [["a", "b"]].map { |row| row.length }
  end
end
"#;

fn emitted_rows() -> String {
    let (emitted, errors) = emit_and_run::real_blog()
        .write("app/models/row_blocks.rb", ROWS)
        .edit(
            "app/controllers/articles_controller.rb",
            "  def index\n",
            "  def index\n    @rows = [RowBlocks.mapped, RowBlocks.eached, RowBlocks.whole]\n",
        )
        .emit(BuildTarget::Typescript);
    assert!(errors.is_empty(), "{errors:?}");
    std::fs::read_to_string(emitted.join("app/models/row_blocks.ts")).expect("row_blocks.ts emitted")
}

fn method<'a>(ts: &'a str, name: &str) -> &'a str {
    let start = ts.find(&format!("static {name}(")).unwrap_or_else(|| panic!("no {name}:\n{ts}"));
    let end = ts[start..].find("\n  }\n").map_or(ts.len(), |e| start + e);
    &ts[start..end]
}

/// Two parameters take the row apart. (An optional parameter is refused on
/// this target, so `|field, unused = nil|` never reaches the arrow.)
#[test]
fn a_block_with_several_parameters_destructures_each_row() {
    let ts = emitted_rows();
    assert!(method(&ts, "mapped").contains("([field, other]) =>"), "{ts}");
    assert!(method(&ts, "eached").contains("([field, other]) =>"), "{ts}");
}

/// A lone parameter keeps the whole row.
#[test]
fn a_lone_parameter_keeps_the_row() {
    let ts = emitted_rows();
    assert!(method(&ts, "whole").contains(".map(row =>"), "{ts}");
}
