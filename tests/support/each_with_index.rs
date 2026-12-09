//! One `each.with_index` contract shared by the interpreted and native lanes.
//!
//! The lowering turns `each.with_index(offset) { |item, index| … }` into
//! `each_with_index`, and a non-zero offset into `index = __with_index_i +
//! offset` at the top of the block. The expected values are what CRuby
//! answers for the source.

pub fn overlay() -> super::emit_and_run::Overlay {
    super::emit_and_run::real_blog().edit(
        "app/models/article.rb",
        "class Article < ApplicationRecord",
        r##"class Article < ApplicationRecord
  def self.offset_indexes
    seen = []
    %w[a b].each.with_index(1) { |item, index| seen << "#{index}#{item}" }
    seen
  end

  def self.offset_beside_an_outer_index
    index = 7
    total = 0
    [10, 20].each.with_index(1) { |item, index| total += item * index }
    "#{index} #{total}"
  end
"##,
    )
}

pub const ASSERTIONS: &str = r#"
raise "an offset: #{Article.offset_indexes.inspect}" unless Article.offset_indexes == ["1a", "2b"]
raise "an offset beside an outer local: #{Article.offset_beside_an_outer_index.inspect}" unless Article.offset_beside_an_outer_index == "7 50"
puts "each.with_index contract passed"
"#;
