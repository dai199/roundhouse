//! `SerializableResource.new(x, serializer: S, scope: u, …).as_json` outside
//! a render, and what active_model_serializers 0.10.16 answers for it on
//! Rails 8.1.4, for the Ruby and the Spinel run.

use super::emit_and_run;

const SERIALIZERS: &[(&str, &str)] = &[
    ("app/serializers/scoped_serializer.rb", "class ScopedSerializer < ActiveModel::Serializer\n  attributes :id, :title\n  attribute(:scoped) { scope }\nend\n"),
    (
        "app/serializers/viewer_serializer.rb",
        "class ViewerSerializer < ActiveModel::Serializer\n  attributes :id\n  attribute :viewer, if: :viewer?\n\n  def viewer\n    current_user.title\n  end\n\n  def viewer?\n    !current_user.nil?\n  end\nend\n",
    ),
    ("app/serializers/admin_serializer.rb", "class AdminSerializer < ActiveModel::Serializer\n  attributes :id\n  attribute(:admin) { current_admin }\nend\n"),
    ("app/serializers/options_serializer.rb", "class OptionsSerializer < ActiveModel::Serializer\n  attributes :id\n  attribute(:given) { instance_options.keys.map(&:to_s).join(\",\") }\nend\n"),
    ("app/serializers/api/card_serializer.rb", "module Api\n  class CardSerializer < ActiveModel::Serializer\n    attributes :id, :title\n  end\nend\n"),
];

const CARD: &str = r#"class ScopeCard
  NOTES = [""]

  def self.note(name, value)
    NOTES << name
    value
  end

  def self.article(article)
    NOTES << "article"
    article
  end

  def self.scoped(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: ScopedSerializer, scope: "ann").as_json
  end

  def self.unscoped(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: ScopedSerializer).as_json
  end

  def self.nil_scope(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: ScopedSerializer, scope: nil).as_json
  end

  def self.ordered(article)
    ActiveModelSerializers::SerializableResource.new(article(article), scope: note("scope", "ann"), serializer: ScopedSerializer).as_json
  end

  def self.viewed(article, user)
    ActiveModelSerializers::SerializableResource.new(article, serializer: ViewerSerializer, scope: user, scope_name: :current_user).as_json
  end

  def self.unviewed(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: ViewerSerializer, scope_name: "current_user").as_json
  end

  def self.administered(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: AdminSerializer, scope: "root", scope_name: :current_admin).as_json
  end

  def self.given(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: OptionsSerializer, scope: "ann", scope_name: :current_user, adapter: :attributes).as_json
  end

  def self.rooted(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: ScopedSerializer, scope: "x", adapter: :json).as_json
  end

  def self.rooted_card(article)
    ActiveModelSerializers::SerializableResource.new(article, serializer: Api::CardSerializer, adapter: "json").as_json
  end
end
"#;

pub fn overlay() -> emit_and_run::Overlay {
    SERIALIZERS.iter().fold(emit_and_run::real_blog(), |app, (path, source)| app.write(path, source)).write("app/models/scope_card.rb", CARD)
}

pub const ASSERTIONS: &str = r##"a = Article.create!(title: "Hello", body: "A long enough body")
b = Article.create!(title: "World", body: "Another long body")
def check(label, got, want)
  raise label + ": " + got.inspect + ", want " + want.inspect unless got == want
end
check("scope", ScopeCard.scoped(a), { id: a.id, title: "Hello", scoped: "ann" })
check("no scope", ScopeCard.unscoped(a), { id: a.id, title: "Hello", scoped: nil })
check("scope: nil", ScopeCard.nil_scope(a), { id: a.id, title: "Hello", scoped: nil })
ScopeCard::NOTES.clear
check("ordered", ScopeCard.ordered(a), { id: a.id, title: "Hello", scoped: "ann" })
check("the value, then the scope", ScopeCard::NOTES, ["article", "scope"])
check("scope_name", ScopeCard.viewed(a, b), { id: a.id, viewer: "World" })
check("scope_name with a nil scope", ScopeCard.viewed(a, nil), { id: a.id })
check("scope_name without a scope", ScopeCard.unviewed(a), { id: a.id })
check("another scope_name", ScopeCard.administered(a), { id: a.id, admin: "root" })
check("instance_options", ScopeCard.given(a), { id: a.id, given: "scope,scope_name" })
check("adapter: :json", ScopeCard.rooted(a), { article: { id: a.id, title: "Hello", scoped: "x" } })
check("adapter: json, a namespaced serializer", ScopeCard.rooted_card(b), { article: { id: b.id, title: "World" } })
puts "resource scope OK"
"##;
