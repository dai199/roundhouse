//! `params.expect(comment: [:commenter, *Comment::TEXT_FIELDS]).merge(article: @article)`: a model constant
//! holding a literal list of keys, splatted into the permitted list, then the owning record merged in for
//! `Comment.new`. The constant is its keys, so the call is the literal-list `expect` the params lowering
//! reads; before, the one splat typed the whole call a String and `merge` on it was refused. Expectations from
//! actionpack and activerecord 8.1.4.1: a permitted pair saves under the merged article whatever
//! `article_id` the request sends, a missing permitted key fails validation, and a resource with no
//! permitted key, a scalar resource or none at all raise `ParameterMissing` (400).

use super::emit_and_run;

const ASSERTIONS: &str = r##"
require "stringio"
# CSRF off, as Rails' test environment has it; this is about the action, not the token.
ActionController::Base.allow_forgery_protection = false
def post_form(path, body)
  env = {
    "REQUEST_METHOD" => "POST", "PATH_INFO" => path, "QUERY_STRING" => "",
    "CONTENT_TYPE" => "application/x-www-form-urlencoded",
    "CONTENT_LENGTH" => body.bytesize.to_s
  }
  status, _body = Main.dispatch_core(env, StringIO.new(body))
  status
end
target = Article.create!(title: "Splat target", body: "A body long enough")
other = Article.create!(title: "Other article", body: "A body long enough")
status = post_form("/articles/#{target.id}/comments", "comment%5Bcommenter%5D=Ann&comment%5Bbody%5D=Hi&comment%5Barticle_id%5D=#{other.id}")
raise "permitted keys: expected 302, got #{status.inspect}" unless status == 302
comment = Comment.find_by(commenter: "Ann")
raise "the permitted comment was not saved" if comment.nil?
raise "body: #{comment.body.inspect}" unless comment.body == "Hi"
raise "article_id #{comment.article_id.inspect}, merged article #{target.id}" unless comment.article_id == target.id
count = Comment.count
status = post_form("/articles/#{target.id}/comments", "comment%5Bcommenter%5D=Bo")
raise "no body: expected 302, got #{status.inspect}" unless status == 302
raise "a comment without a body was saved" unless Comment.count == count
[["comment%5Bother%5D=1", 400], ["comment=oops", 400], ["commenter=Flat", 400]].each do |body, want|
  status = post_form("/articles/#{target.id}/comments", body)
  raise "#{body}: expected #{want} as Rails answers, got #{status.inspect}" unless status == want
end
puts "expect constant splat passed"
"##;

fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit("app/models/comment.rb", "class Comment < ApplicationRecord\n", "class Comment < ApplicationRecord\n  TEXT_FIELDS = %i[body].freeze\n\n")
        .edit("app/controllers/comments_controller.rb", "@article.comments.build(comment_params)", "Comment.new(comment_params)")
        .edit(
            "app/controllers/comments_controller.rb",
            "params.expect(comment: [ :commenter, :body ])",
            "params.expect(comment: [ :commenter, *Comment::TEXT_FIELDS ]).merge(article: @article)",
        )
}

/// The Spinel emit, short of its toolchain: the literal-list `expect` reports no error there either.
#[test]
fn the_spinel_emit_takes_the_splatted_constant() {
    let (_tree, errors) = app().emit(roundhouse::project::BuildTarget::Spinel);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn a_splatted_constant_list_is_its_permitted_keys() {
    let run = app().run_ruby(ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("expect constant splat passed"), "{}", run.stdout);
}

/// A splat of a constant this cannot read (here, one a method computes) is not a list of keys, so the
/// call keeps its refusal rather than permitting keys it does not know.
#[test]
fn a_splatted_computed_constant_is_still_refused() {
    let errors = app()
        .edit("app/models/comment.rb", "  TEXT_FIELDS = %i[body].freeze\n", "  TEXT_FIELDS = %w[body].map(&:to_sym).freeze\n")
        .check_errors();
    assert!(errors.iter().any(|e| e.contains("no known method `merge`")), "{errors:?}");
}
