# The Rails side of tests/jbuilder_dynamic_partial_forms.rs: the same
# schema, rows and templates rendered by Rails 8.1.4 + jbuilder 2.15.1.
# Run: ruby tests/support/jbuilder_dynamic_partial_forms/oracle.rb
require_relative "../rails_oracle"
exit 77 unless RailsOracle.available?("railties", "actionpack", "activerecord", jbuilder: "2.15.1", sqlite3: ">= 2.9")
RailsOracle.activate("railties", "actionpack", "actionview", "activerecord", jbuilder: "2.15.1", sqlite3: ">= 2.9")
require "rails"
require "active_record"
require "action_controller/railtie"
require "jbuilder"
require "rack/mock"
require "tmpdir"

root = Dir.mktmpdir("jbuilder-dynamic-partial-forms")
at_exit { FileUtils.rm_rf(root) }
views = File.join(root, "app/views")
record = "type = @thing.class.name.underscore\njson.partial!(@thing, partial: \"\#{type.pluralize}/\#{type}\", as: @thing.class.name.underscore.to_sym, cached: true)\n"
path = "type = @thing.class.name.underscore\njson.partial!(\"api/\#{type.pluralize}/\#{type}\", type.to_sym => @thing)\n"
{
  "widgets/_widget.json.jbuilder" => "json.id widget.id\njson.name widget.name\n",
  "gadgets/_gadget.json.jbuilder" => "json.gadget gadget.name\njson.size gadget.size\n",
  "api/widgets/_widget.json.jbuilder" => "json.api_widget widget.name\n",
  "api/gadgets/_gadget.json.jbuilder" => "json.api_gadget gadget.size\n",
  "things/_labelled.json.jbuilder" => "json.label label\n",
  "things/_klass.json.jbuilder" => "json.k local_assigns[:class]\n",
  "things/missing_local.json.jbuilder" => "kind = \"missing\"\njson.partial!(\"things/\#{kind}\", widget: @thing, note: raise(\"stop\"))\n",
  "things/missing_key_local.json.jbuilder" => "kind = \"missing\"\nkey = :widget\njson.partial!(\"things/\#{kind}\", key => @thing, note: raise(\"stop\"))\n",
  "things/snapshot.json.jbuilder" => "kind = \"labelled\"\nlabel = \"old\"\njson.partial!(\"things/\#{kind}\", label: label, note: (label = \"new\"))\n",
  "things/snapshot_key.json.jbuilder" => "kind = \"labelled\"\nkey = :label\nvalue = \"old\"\njson.partial!(\"things/\#{kind}\", key => value, note: (value = \"new\"))\n",
  "things/temp_names.json.jbuilder" => "kind = \"labelled\"\n__lit0_1 = \"a\"\njb_lit0_1 = \"b\"\njson.partial!(\"things/\#{kind}\", label: \"x\".upcase, note: \"y\".upcase)\njson.old __lit0_1\njson.new jb_lit0_1\n",
  "things/temp_key_names.json.jbuilder" => "kind = \"labelled\"\nkey = :label\n__lval0_0 = \"a\"\njb_lval0_0 = \"b\"\njson.partial!(\"things/\#{kind}\", key => \"x\")\njson.old __lval0_0\njson.new jb_lval0_0\n",
  "things/as_nil.json.jbuilder" => "json.partial!(@thing, as: params[:local])\n",
  "things/keyword_key.json.jbuilder" => "kind = \"klass\"\nkey = :class\njson.partial!(\"things/\#{kind}\", key => \"hello\")\n",
  "things/key_after_literal.json.jbuilder" => "kind = \"labelled\"\nkey = :label\njson.partial!(\"things/\#{kind}\", label: \"old\", key => \"new\")\n",
  "things/record.json.jbuilder" => record,
  "things/ignored.json.jbuilder" => "json.partial!(@thing, partial: \"nope/\#{@thing.id}\", as: :widget)\n",
  "things/other_name.json.jbuilder" => "json.partial!(@thing, as: \"other\".to_sym)\n",
  "things/path.json.jbuilder" => path,
  "things/listed.json.jbuilder" => "json.results(@things) do |item|\n  type = item.class.name.underscore\n  json.partial!(item, partial: \"\#{type.pluralize}/\#{type}\", as: type.to_sym, cached: true)\nend\n",
}.each do |file, source|
  FileUtils.mkdir_p(File.dirname(File.join(views, file)))
  File.write(File.join(views, file), source)
end

class DynamicPartialFormsOracle < Rails::Application
  config.eager_load = false
  config.secret_key_base = "jbuilder-dynamic-partial-forms-oracle"
  config.hosts.clear
  config.logger = Logger.new(File::NULL)
end
DynamicPartialFormsOracle.config.root = root
DynamicPartialFormsOracle.initialize!
ActiveRecord::Base.establish_connection(adapter: "sqlite3", database: ":memory:")
ActiveRecord::Schema.verbose = false
ActiveRecord::Schema.define do
  create_table("widgets") { |t| t.string "name"; t.integer "size" }
  create_table("gadgets") { |t| t.string "name"; t.integer "size" }
  create_table("sprockets") { |t| t.string "name" }
end
class Widget < ActiveRecord::Base; end
class Gadget < ActiveRecord::Base; end
class Sprocket < ActiveRecord::Base; end
class ThingsController < ActionController::Base
  prepend_view_path File.join(Rails.root, "app/views")
  %w[record ignored other_name path as_nil keyword_key key_after_literal missing_local missing_key_local snapshot snapshot_key temp_names temp_key_names].each do |action|
    define_method(action) { @thing = params[:model].constantize.find(params[:id]) }
  end
  def listed = (@things = Widget.order(:id).to_a)
end
Widget.create!(name: "alpha", size: 3)
Gadget.create!(name: "beta", size: 5)
Sprocket.create!(name: "gamma")

[
  ["record", "Widget"], ["record", "Gadget"], ["ignored", "Widget"], ["other_name", "Widget"],
  ["path", "Widget"], ["path", "Gadget"], ["path", "Sprocket"], ["listed", nil],
  ["as_nil", "Widget"], ["keyword_key", "Widget"], ["key_after_literal", "Widget"],
  ["missing_local", "Widget"], ["missing_key_local", "Widget"],
  ["snapshot", "Widget"], ["snapshot_key", "Widget"], ["temp_names", "Widget"], ["temp_key_names", "Widget"],
].each do |action, model|
  env = Rack::MockRequest.env_for("/things/1/#{action}.json")
  env["action_dispatch.request.path_parameters"] = {controller: "things", action: action, id: "1", model: model, format: "json"}
  label = [action, model&.downcase].compact.join(" ")
  begin
    _, _, body = ThingsController.action(action).call(env)
    out = +""
    body.each { |part| out << part }
    puts "#{label}: #{out}"
  rescue => e
    cause = e.cause ? " (cause #{e.cause.class}: #{e.cause.message.lines.first.strip})" : ""
    puts "#{label}: #{e.class}#{cause}"
  end
end
