//! A model refuses the request's params that no `permit` answered, as Rails 8.1.4.1 does for each of these. Shared with the
//! Spinel lane.

use super::emit_and_run;

pub const TEST: &str = "test/controllers/tags_controller_test.rb";

const ROUTES: &str = r####"  root "articles#index"
  get "/new_raw", to: "tags#new_raw"
  get "/create_required", to: "tags#create_required"
  get "/update_raw", to: "tags#update_raw"
  get "/helper_raw", to: "tags#helper_raw"
  get "/merged", to: "tags#merged"
  get "/fetched", to: "tags#fetched"
  get "/conditions", to: "tags#conditions"
  get "/permitted", to: "tags#permitted"
  get "/all_permitted", to: "bangs#all_permitted"
  get "/marked", to: "bangs#marked"
  get "/returned", to: "tags#returned"
  get "/copied", to: "tags#copied"
  get "/expected", to: "tags#expected"
  get "/missing", to: "tags#missing"
  get "/no_value", to: "tags#no_value"
  get "/either", to: "tags#either"
  get "/text", to: "tags#text"
  get "/one_value", to: "tags#one_value"
"####;

const CONTROLLER: &str = r####"class TagsController < ApplicationController
  def new_raw
    show_tag(Tag.new(params[:tag]))
  end

  def create_required
    show_tag(Tag.create!(params.require(:tag)))
  end

  def update_raw
    t = Tag.find(1)
    t.update(params[:tag])
    show_tag(t)
  end

  def helper_raw
    show_tag(Tag.new(raw_tag))
  end

  def merged
    show_tag(Tag.new(params[:tag].merge(name: "m")))
  end

  def fetched
    show_tag(Tag.new(params.fetch(:tag, {})))
  end

  def conditions
    show_tag(Tag.find_by(params[:tag]))
  end

  def permitted
    show_tag(Tag.new(params.require(:tag).permit(:name)))
  end

  def expected
    show_tag(Tag.new(params.expect(tag: [:name])))
  end

  def missing
    show_tag(Tag.new(params[:nothing]))
  end

  def no_value
    show_tag(Tag.new(params.fetch(:nothing, {})))
  end

  def either
    show_tag(Tag.new(either_tag))
  end

  def text
    show_tag(Tag.where(params[:q]).first)
  end

  def one_value
    show_tag(Tag.new(name: params[:tag][:name]))
  end

  def returned
    show_tag(Tag.new(own_or_raw))
  end

  def copied
    attrs = params[:tag]
    attrs = params.require(:tag).permit(:name) if attrs
    copy = attrs
    show_tag(Tag.new(copy))
  end

  private

  def own_or_raw
    return { name: "own" } if params[:q]
    params[:tag]
  end

  def show_tag(tag)
    render plain: "#{tag.name}-#{tag.secret}"
  end

  def raw_tag
    params[:tag]
  end

  def either_tag
    attrs = params[:tag]
    attrs = params.require(:tag).permit(:name) unless attrs.nil?
    attrs
  end
end
"####;

/// `permit!` marks the object itself, so what it was called on is permitted wherever it is read again.
const BANGS: &str = r####"class BangsController < ApplicationController
  def all_permitted
    render plain: Tag.new(params.require(:tag).permit!).secret
  end

  def marked
    params.permit!
    render plain: Tag.new(params[:tag]).secret
  end
end
"####;

const CASES: &str = r####"require "test_helper"

class TagsControllerTest < ActionDispatch::IntegrationTest
  setup do
    Tag.create!(id: 1, name: "t", secret: "kept")
  end

  test "new_raw" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/new_raw?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "create_required" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/create_required?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "update_raw" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/update_raw?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "helper_raw" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/helper_raw?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "merged" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/merged?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "fetched" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/fetched?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "conditions" do
    assert_raises(ActiveModel::ForbiddenAttributesError) { get "/conditions?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27" }
    assert_equal "kept", Tag.find(1).secret
    assert_equal 1, Tag.count
  end

  test "permitted" do
    get "/permitted?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "a-", response.body
  end

  test "all_permitted" do
    get "/all_permitted?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "EVIL", response.body
  end

  test "marked" do
    get "/marked?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "EVIL", response.body
  end

  test "returned" do
    get "/returned?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "own-", response.body
  end

  test "copied" do
    get "/copied?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "a-", response.body
  end

  test "expected" do
    get "/expected?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "a-", response.body
  end

  test "missing" do
    get "/missing?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "-", response.body
  end

  test "no_value" do
    get "/no_value?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "-", response.body
  end

  test "either" do
    get "/either?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "a-", response.body
  end

  test "text" do
    get "/text?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "t-kept", response.body
  end

  test "one_value" do
    get "/one_value?tag[name]=a&tag[secret]=EVIL&q=secret+%3D+%27kept%27"
    assert_equal "a-", response.body
  end
end
"####;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "db/schema.rb",
            "  create_table \"articles\"",
            "  create_table \"tags\", force: :cascade do |t|\n    t.string \"name\"\n    t.string \"secret\"\n  end\n\n  create_table \"articles\"",
        )
        .edit("config/routes.rb", "  root \"articles#index\"\n", ROUTES)
        .write("app/models/tag.rb", "class Tag < ApplicationRecord\nend\n")
        .write("app/controllers/tags_controller.rb", CONTROLLER)
        .write("app/controllers/bangs_controller.rb", BANGS)
        .write(TEST, CASES)
}
