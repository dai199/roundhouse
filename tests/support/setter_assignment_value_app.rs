//! `x.attr = v` evaluates to `v`, whatever the writer returns. With `v` typed only gradually the expression was given
//! the writer's own return: campfire's `Current#session=` ends in `self.user = …`, so `Current.session = session`
//! (the class-side writer CurrentAttributes generates) was declared to answer a User, and Spinel raised TypeError
//! unboxing the Session it actually answers. The attribute's reader now says what the assignment holds. Shared by
//! `emit_and_run::setter_assignment_value` (ruby) and `spinel_toolchain::setter_assignment_value`.

use super::emit_and_run;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog().write(
        "app/models/current.rb",
        "class Current < ActiveSupport::CurrentAttributes\n  attribute :comment, :article\n\n  def comment=(value)\n    super(value)\n    self.article = comment.article if value.present?\n  end\n\n  def pin_first\n    self.article = Article.first\n  end\nend\n",
    )
}

pub const SCRIPT: &str = r#"a = Article.create!(title: "Owner", body: "A body long enough to pass validation.")
c = Comment.create!(article: a, commenter: "Ann", body: "Hello there")
held = (Current.comment = c)
raise "assignment value: #{held.class}" unless held.equal?(c)
raise "article: #{Current.article&.title.inspect}" unless Current.article.title == "Owner"
puts "setter assignment value"
"#;
