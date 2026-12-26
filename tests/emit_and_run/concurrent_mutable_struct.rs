//! `Concurrent::MutableStruct.new(:a, …)` is the class a `Struct.new(:a, …)` is (#2138).

use super::concurrent_mutable_struct_app as contract;
use super::emit_and_run;
use roundhouse::project::BuildTarget;

#[test]
fn a_mutable_struct_and_its_subclass_answer_their_members() {
    let run = contract::app().run_ruby(contract::SCRIPT);
    run.assert_passes();
    assert_eq!(run.stdout, contract::EXPECTED, "stderr:\n{}", run.stderr);
    assert!(contract::app().emit(BuildTarget::Spinel).1.is_empty());
}

/// The rest of what both structs answer, which the Spinel tree has for neither.
#[test]
fn a_mutable_struct_answers_what_a_struct_does() {
    contract::app()
        .run_ruby("c = Shelf::Config.default\nc[:label] = \"set\"\ngot = [c.to_a, c.values, c.to_h, c[0], c.members, c == Shelf::Config.new(3, \"set\"), c == Shelf::Config.new(4)]\nraise got.inspect unless got == [[3, \"set\"], [3, \"set\"], { size: 3, label: \"set\" }, 3, [:size, :label], true, false]\n")
        .assert_passes();
}

/// It takes no `keyword_init:`: the Hash is no member's name, and the gem raises TypeError.
#[test]
fn a_mutable_struct_given_an_option_stays_reported() {
    let (_, errors) = contract::app()
        .write("app/models/point_pair.rb", "PointPair = Concurrent::MutableStruct.new(:x, keyword_init: true)\n")
        .write("app/models/article_box.rb", "class ArticleBox\nend\n")
        .emit(BuildTarget::Spinel);
    assert!(errors.iter().any(|e| e.contains("Concurrent::MutableStruct")), "{errors:#?}");
}

/// A struct constant beside its subclass, each named without the module: the subclass's file loads the struct's first.
#[test]
fn a_subclass_of_a_struct_constant_beside_it_loads() {
    emit_and_run::real_blog()
        .write("app/lib/shelf/config.rb", "module Shelf\n  Settings = Struct.new(:size, :label)\n\n  class Config < Settings\n    def label = super || \"plain\"\n  end\nend\n")
        .run_ruby("c = Shelf::Config.new(3)\nraise c.label unless [c.size, c.label] == [3, \"plain\"]\n")
        .assert_passes();
}

/// concurrent-ruby takes a member twice, and keeps a member's reader over one the block defines: neither is a `Struct`'s.
#[test]
fn a_mutable_struct_that_differs_from_a_struct_stays_reported() {
    for source in [
        "PointPair = Concurrent::MutableStruct.new(:x, :x)\n",
        "class PointPair < Concurrent::MutableStruct.new(:x, :x)\nend\n",
        "PointPair = Concurrent::MutableStruct.new(:x) do\n  def x = 99\nend\n",
        "PointPair = Concurrent::MutableStruct.new(:x) do\n  [:x].each { |name| define_method(name) { 99 } }\nend\n",
    ] {
        let (_, errors) = contract::app()
            .write("app/models/point_pair.rb", source)
            .write("app/models/article_box.rb", "class ArticleBox\nend\n")
            .emit(BuildTarget::Spinel);
        assert!(!errors.is_empty(), "{source}");
    }
}

/// `::Tag` is the top level's, whatever the module beside it holds.
#[test]
fn a_rooted_superclass_is_not_the_struct_beside_it() {
    emit_and_run::real_blog()
        .write("app/lib/tally.rb", "module Tally\n  ArgumentError = Struct.new(:value)\n\n  class Failure < ::ArgumentError\n  end\nend\n")
        .run_ruby("raise Tally::Failure.superclass.inspect unless Tally::Failure.superclass.equal?(::ArgumentError)\n")
        .assert_passes();
}
