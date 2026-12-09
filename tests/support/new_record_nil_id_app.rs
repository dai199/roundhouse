//! A record not saved yet has a nil `id`, as Rails' `Model.new.id` does, and the insert gives it its key. lobsters'
//! story form asked `f.object.id && …` and `value.to_i == record.id`, which the `0` the key used to hold answered
//! the other way. Shared by `emit_and_run::new_record_nil_id` (ruby) and `spinel_toolchain::new_record_nil_id`.

use super::emit_and_run;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
}

pub const SCRIPT: &str = r#"a = Article.new(title: "Nil until saved", body: "A body long enough to pass validation.")
before = [a.id.nil?, a.id ? "has id" : "no id", 0 == a.id, a.to_key.nil?]
raise "before save: #{before.inspect}" unless before == [true, "no id", false, true]
a.save!
after = [a.id.nil?, a.id > 0, Article.find(a.id).title]
raise "after save: #{after.inspect}" unless after == [false, true, "Nil until saved"]
c = Comment.new(article: Article.new(title: "Parent", body: "A body long enough to pass validation."), commenter: "Ann", body: "Hello there")
c.save!
raise "autosaved parent: #{[c.article_id, c.article.id].inspect}" unless !c.article_id.nil? && c.article_id == c.article.id
puts "new record id is nil"
"#;
