//! The locals of a read with a nullable predicate are numbered within the method that holds them (#1916): a model's
//! output does not follow the reads lowered before it, for another model, another target or on another thread.

use roundhouse::build_target::BuildTarget;

use super::emit_and_run;

/// `comments.article_id` is nullable, so each `where(article_id: @id)` picks its SQL at run time.
fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit("db/schema.rb", "    t.integer \"article_id\", null: false\n", "    t.integer \"article_id\"\n")
        .edit("app/models/comment.rb", "  belongs_to :article\n", "  belongs_to :article, optional: true\n")
        .edit(
            "app/models/article.rb",
            "  has_many :comments, dependent: :destroy\n",
            "  has_many :comments, dependent: :destroy\n\n  def two_reads\n    first = Comment.where(article_id: @id).to_a\n    second = Comment.where(article_id: @id).count\n    [first.map(&:body), second]\n  end\n\n  def in_block\n    [10, 20].map { |n| Comment.where(article_id: @id).count + n + Comment.where(article_id: @id).count }\n  end\n",
        )
}

fn article(app: emit_and_run::Overlay, target: BuildTarget) -> String {
    let (emitted, errors) = app.emit(target);
    assert!(errors.is_empty(), "{errors:?}");
    std::fs::read_to_string(emitted.join("app/models/article.rb")).expect("app/models/article.rb")
}

fn read_locals(source: &str, method: &str) -> Vec<String> {
    let body = source.split(&format!("  def {method}\n")).nth(1).expect(method).split("\n  end\n").next().unwrap();
    let mut out: Vec<String> = Vec::new();
    for word in body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|word| word.starts_with("__rh_value_")) {
        if !out.iter().any(|seen| seen == word) {
            out.push(word.to_string());
        }
    }
    out
}

#[test]
fn the_reads_of_a_method_keep_apart() {
    app()
        .run_ruby(
            r##"article = Article.create!(title: "Reads", body: "long enough body")
Comment.create!(article: article, commenter: "a", body: "one")
Comment.create!(article: article, commenter: "b", body: "two")
Comment.create!(article: article, commenter: "c", body: "orphan").update_columns(article_id: nil)
raise article.two_reads.inspect unless article.two_reads == [["one", "two"], 2]
raise article.in_block.inspect unless article.in_block == [14, 24]
raise Article.new.two_reads.inspect unless Article.new.two_reads == [["orphan"], 1]
raise article.comments.map(&:body).inspect unless article.comments.map(&:body) == ["one", "two"]
"##,
        )
        .assert_passes();
}

#[test]
fn a_read_s_locals_are_numbered_within_its_method() {
    let source = article(app(), BuildTarget::Ruby);
    for method in ["two_reads", "in_block"] {
        assert_eq!(read_locals(&source, method), ["__rh_value_0_1", "__rh_value_0_2"], "{source}");
    }
    assert_eq!(read_locals(&source, "comments"), ["__rh_value_0_1"], "{source}");
}

#[test]
fn a_model_s_output_does_not_follow_the_reads_lowered_before_it() {
    let alone = article(app(), BuildTarget::Ruby);
    article(app(), BuildTarget::Spinel);
    assert_eq!(article(app(), BuildTarget::Ruby), alone, "after another target");
    let another_model = app()
        .write("app/models/tag.rb", "class Tag < ApplicationRecord\n  validates :name, presence: true\nend\n")
        .edit("db/schema.rb", "  create_table \"comments\"", "  create_table \"tags\", force: :cascade do |t|\n    t.string \"name\"\n  end\n\n  create_table \"comments\"");
    assert_eq!(article(another_model, BuildTarget::Ruby), alone, "beside another model");
    let at_once: Vec<String> = std::thread::scope(|scope| {
        let emits: Vec<_> = (0..3).map(|_| scope.spawn(|| article(app(), BuildTarget::Ruby))).collect();
        emits.into_iter().map(|emit| emit.join().expect("emit")).collect()
    });
    for source in at_once {
        assert_eq!(source, alone, "beside emits on other threads");
    }
}
