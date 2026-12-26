//! `valid?` on a class with no table: its validation callbacks run in every form they are declared in, and `on: :create` is
//! not taken when no context is given. The block form of `before_validation` was never called, and a new form object
//! failed its `on: :create` validations each time. The expected values are Active Model 8.1.4's.

use super::emit_and_run;

const FORM: &str = r##"class SignupForm
  include ActiveModel::Model
  include ActiveModel::Attributes
  include ActiveModel::Validations::Callbacks

  attribute :name, :string
  attribute :age, :integer, default: 3

  before_validation { self.name = name.strip if name }
  after_validation :note
  after_validation { errors.add(:name, "late") if name == "late" }

  validates :name, presence: true
  validates :age, presence: true, on: :create
  validates :name, length: { maximum: 3 }, on: :update

  def noted = @noted.to_s
  def self.age_label = human_attribute_name(:age)

  private

  def note
    @noted = "#{@noted}#{errors.size}"
  end
end
"##;

const PLAIN: &str = r##"class PlainForm
  include ActiveModel::Validations

  attr_accessor :title, :log

  validates :title, presence: true, on: :create

  def persisted? = false
end
"##;

pub const SCRIPT: &str = r##"def same(name, got, want) = got == want || raise("#{name}: want #{want.inspect}, got #{got.inspect}")
form = SignupForm.new(name: "  Al  ", age: nil)
same "valid", [form.valid?, form.name, form.noted], [true, "Al", "0"]
same "create", [form.valid?(:create), form.errors.full_messages], [false, ["Age can't be blank"]]
same "update", [form.valid?(:update), SignupForm.new(name: "Alan").valid?(:update)], [true, false]
same "noted", form.noted, "010"
blank = SignupForm.new
same "blank", [blank.valid?, blank.noted, blank.invalid?], [false, "1", true]
late = SignupForm.new(name: "late")
same "late", [late.valid?, late.errors.full_messages], [true, ["Name late"]]
same "attributes", SignupForm.new(name: "Al").attributes, { "name" => "Al", "age" => 3 }
name = SignupForm.model_name
same "name", [name.name, name.human, name.param_key, name.singular, name.plural, name.route_key, name.element, name.i18n_key],
  ["SignupForm", "Signup form", "signup_form", "signup_form", "signup_forms", "signup_forms", "signup_form", :signup_form]
same "labels", [SignupForm.human_attribute_name(:name), SignupForm.age_label], ["Name", "Age"]
plain = PlainForm.new
same "plain", [plain.valid?, plain.valid?(:create)], [true, false]
puts "active model passed"
"##;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog().write("app/models/signup_form.rb", FORM).write("app/models/plain_form.rb", PLAIN)
}
