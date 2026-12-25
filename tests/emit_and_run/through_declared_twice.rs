//! A `has_many … through:` declared twice under one name: the last
//! declaration is the association, read and preloaded, as on Rails.

use super::emit_and_run;

#[test]
fn the_last_declaration_of_a_through_is_read() {
    let run = emit_and_run::real_blog()
        .edit(
            "db/schema.rb",
            "  create_table \"articles\"",
            "  create_table \"labels\", force: :cascade do |t|\n    t.string \"text\"\n  end\n\n  create_table \"labelings\", force: :cascade do |t|\n    t.integer \"article_id\"\n    t.integer \"label_id\"\n  end\n\n  create_table \"articles\"",
        )
        .write("app/models/label.rb", "class Label < ApplicationRecord\n  has_many :labelings\nend\n")
        .write(
            "app/models/labeling.rb",
            "class Labeling < ApplicationRecord\n  belongs_to :article\n  belongs_to :label\nend\n",
        )
        .edit(
            "app/models/article.rb",
            "class Article < ApplicationRecord\n",
            r#"class Article < ApplicationRecord
  has_many :labelings
  has_many :picked, -> { where(text: "a") }, through: :labelings, source: :label
  has_many :picked, -> { where(text: "b") }, through: :labelings, source: :label
  has_many :labels, through: :labelings
  has_many :labels, through: :labelings

  def self.read_labels
    article = Article.create!(title: "Labeled", body: "A body that is long enough")
    [ "a", "b" ].each { |text| Labeling.create!(article_id: article.id, label_id: Label.create!(text: text).id) }
    fresh = Article.find(article.id)
    preloaded = Article.includes(:picked).find(article.id)
    [ fresh.picked.map(&:text), fresh.labels.map(&:text).sort, preloaded.picked.map(&:text) ]
  end
"#,
        )
        .run_ruby(
            r#"got = Article.read_labels
raise got.inspect unless got == [["b"], ["a", "b"], ["b"]]
puts "the last declaration is read"
"#,
        );
    run.assert_passes();
    assert!(run.stdout.contains("the last declaration is read"), "{}", run.stdout);
}
