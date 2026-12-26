//! `typed_store` keeps YAML text, and no strict target's runtime reads or writes it (#1265).

#[path = "support/emit_and_run.rs"]
#[allow(dead_code)]
mod emit_and_run;

use roundhouse::project::BuildTarget;

#[test]
fn a_typed_store_is_an_error_on_a_target_without_its_runtime() {
    let app = || {
        let last = "  validates :body, presence: true, length: { minimum: 10 }\n";
        emit_and_run::real_blog()
            .edit("db/schema.rb", "    t.string \"title\"\n", "    t.string \"title\"\n    t.text \"settings\"\n")
            .edit("app/models/article.rb", last, &format!("{last}\n  typed_store :settings do |s|\n    s.integer :level\n  end\n"))
    };
    for target in [
        BuildTarget::Rust,
        BuildTarget::Typescript,
        BuildTarget::TypescriptWorker,
        BuildTarget::Go,
        BuildTarget::Python,
        BuildTarget::Crystal,
        BuildTarget::Elixir,
        BuildTarget::Kotlin,
        BuildTarget::Swift,
        BuildTarget::CSharp,
    ] {
        let (_, errors) = app().emit(target);
        assert!(errors.iter().any(|e| e.contains("typed_store not supported")), "{target:?}: {errors:?}");
    }
    app().run_ruby("a = Article.new(title: \"T\", body: \"A long enough body.\")\na.level = 3\nraise a.level.inspect unless a.level == 3\n").assert_passes();
}
