# db.rb RAILS_AR_TEST_DIR OUT : the suite's own schema and fixtures in OUT/suite.sqlite3, and OUT/schema.rb dumped from it
T, OUT = ARGV
%w[activesupport activemodel activerecord].each { |g| gem g, "8.1.4" }
require "active_record"; require "active_record/fixtures"; require "active_support/all"; require "sqlite3"; require "bcrypt"
$:.unshift T
File.delete("#{OUT}/suite.sqlite3") if File.exist?("#{OUT}/suite.sqlite3")
module ARTest; def self.connection_name = "sqlite3"; end
class ActiveRecord::Base; def self.lease = lease_connection; end
require "support/adapter_helper"
class ActiveRecord::TestCase; extend AdapterHelper rescue nil; end
include AdapterHelper
ActiveRecord.raise_on_missing_required_finder_order_columns = false rescue nil
db = { adapter: "sqlite3", database: "#{OUT}/suite.sqlite3" }
ActiveRecord::Base.configurations = { "arunit" => db.transform_keys(&:to_s), "arunit2" => db.transform_keys(&:to_s).merge("database" => ":memory:") }
ActiveRecord::Base.establish_connection(:arunit)
ActiveRecord::Schema.verbose = false
# The tables at the end are on a second connection the suite has; they are made in the one database here.
%w[arunit2_model course college professor].each { |m| require "models/#{m}" }
ARUnit2Model.establish_connection(:arunit)
# Not the second connection's `dogs`, which would replace the first's.
eval File.read("#{T}/schema/schema.rb").sub(/^OtherDog\..*$/, ""), TOPLEVEL_BINDING, "#{T}/schema/schema.rb"
File.open("#{OUT}/schema.rb", "w") { |f| ActiveRecord::SchemaDumper.dump(ActiveRecord::Base.connection_pool, f) }
# Each fixture file the suite's tables take, written as the suite's own loader does.
Object.const_set(:FIXTURES_ROOT, "#{T}/fixtures"); Object.const_set(:ASSETS_ROOT, "#{T}/assets")
$stderr.puts "models that do not load alone:" if ENV["V"]
Dir["#{T}/models/*.rb"].sort.each { |f| begin; require f; rescue StandardError, LoadError, NotImplementedError => e; $stderr.puts "#{File.basename f}: #{e.class} #{e.message.lines.first}"; end }
tables = ActiveRecord::Base.lease_connection.tables; loaded = 0; ids = {}
Dir["#{T}/fixtures/*.yml"].map { |f| File.basename(f, ".yml") }.select { |t| tables.include?(t) }.each do |t|
  ActiveRecord::FixtureSet.create_fixtures("#{T}/fixtures", [t]).each do |set|
    key = set.model_class&.primary_key
    ids[t] = { "class" => set.model_class&.name, "ids" => set.fixtures.to_h { |label, f| [label, key.is_a?(String) ? f[key] : nil] } }
  end
  loaded += 1
rescue StandardError => e
  $stderr.puts "fixture #{t}: #{e.class} #{e.message.lines.first}"
end
require "json"; File.write("#{OUT}/fixtures.json", JSON.generate(ids))
puts "fixtures #{loaded}"
puts "tables #{ActiveRecord::Base.lease_connection.tables.size}"
