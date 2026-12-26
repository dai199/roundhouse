use super::emit_and_run;
use super::render_json_options_app::{TEST, app};

#[test]
fn a_render_json_writes_the_columns_its_options_choose() {
    app().run_test(TEST).assert_passes();
}

/// Not a call on each value: a Hash and an Array hand `methods:` on to their members, and an `as_json` of the app's own reads
/// it or does not. The answers are Rails 8.1.4.1's.
#[test]
fn a_methods_option_goes_to_the_values_own_as_json() {
    const FILE: &str = "test/controllers/shapes_controller_test.rb";
    emit_and_run::real_blog()
        .edit(
            "db/schema.rb",
            "  create_table \"articles\"",
            "  create_table \"tags\", force: :cascade do |t|\n    t.string \"name\"\n    t.string \"secret\"\n  end\n\n  create_table \"owns\", force: :cascade do |t|\n    t.string \"name\"\n  end\n\n  create_table \"sups\", force: :cascade do |t|\n    t.string \"name\"\n    t.string \"secret\"\n  end\n\n  create_table \"articles\"",
        )
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  get \"/in_a_hash\", to: \"shapes#in_a_hash\"\n  get \"/a_list\", to: \"shapes#a_list\"\n  get \"/own\", to: \"shapes#own\"\n  get \"/own_super\", to: \"shapes#own_super\"\n",
        )
        .write("app/models/tag.rb", "class Tag < ApplicationRecord\n  def shout\n    name.upcase\n  end\nend\n")
        .write("app/models/own.rb", "class Own < ApplicationRecord\n  def shout\n    \"O\"\n  end\n\n  def as_json(options = nil)\n    { \"own\" => name }\n  end\nend\n")
        .write("app/models/sup.rb", "class Sup < ApplicationRecord\n  def shout\n    \"S\"\n  end\n\n  def as_json(options = nil)\n    super(options).merge(\"x\" => 1)\n  end\nend\n")
        .write(
            "app/controllers/shapes_controller.rb",
            r#"class ShapesController < ApplicationController
  def in_a_hash
    render json: { "tag" => Tag.find(1) }, methods: [:shout]
  end

  def a_list
    render json: pick("all"), except: [:secret], methods: [:shout]
  end

  def own
    render json: Own.find_by(id: 1), methods: [:shout]
  end

  def own_super
    render json: Sup.find_by(id: 1), only: [:name], methods: [:shout]
  end

  private

  def pick(which)
    which == "all" ? Tag.all.to_a : Tag.find_by(id: 1)
  end
end
"#,
        )
        .write(
            FILE,
            r#"require "test_helper"

class ShapesControllerTest < ActionDispatch::IntegrationTest
  setup do
    Tag.create!(id: 1, name: "t", secret: "s")
    Own.create!(id: 1, name: "o")
    Sup.create!(id: 1, name: "u", secret: "s")
  end

  test "each value reads the options itself" do
    get "/in_a_hash"
    assert_equal '{"tag":{"id":1,"name":"t","secret":"s","shout":"T"}}', response.body
    get "/a_list"
    assert_equal '[{"id":1,"name":"t","shout":"T"}]', response.body
    get "/own"
    assert_equal '{"own":"o"}', response.body
    get "/own_super"
    assert_equal '{"name":"u","shout":"S","x":1}', response.body
  end
end
"#,
        )
        .run_test(FILE)
        .assert_passes();
}
