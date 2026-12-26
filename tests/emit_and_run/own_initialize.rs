//! A record's own `initialize` is dropped for the one written from its columns, and `check` says so. Rails 8.1.4.1 runs it.

use super::emit_and_run;
use roundhouse::build_target::BuildTarget;

fn errors(model: &str) -> Vec<String> {
    let app = emit_and_run::real_blog().write("app/models/article.rb", model);
    let (_, errors) = app.emit(BuildTarget::Ruby);
    errors.into_iter().filter(|e| e.contains("`initialize`")).collect()
}

#[test]
fn a_records_own_initialize_is_an_error() {
    let own = errors("class Article < ApplicationRecord\n  has_many :comments, dependent: :destroy\n\n  def initialize(attributes = nil)\n    super\n    self.title ||= \"Untitled\"\n  end\nend\n");
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(own[0].contains("`initialize` of `Article` is not modelled"), "{own:?}");
}

#[test]
fn an_initialize_that_changes_nothing_or_is_another_class_s_is_not() {
    let handed_on = errors("class Article < ApplicationRecord\n  has_many :comments, dependent: :destroy\n\n  def initialize(*args)\n    super\n  end\nend\n");
    assert!(handed_on.is_empty(), "{handed_on:?}");
    let inner = errors("class Article < ApplicationRecord\n  has_many :comments, dependent: :destroy\n\n  class Matcher\n    def initialize(word)\n      @word = word\n    end\n  end\nend\n");
    assert!(inner.is_empty(), "{inner:?}");
}
