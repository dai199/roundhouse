# ar/rails.rb WORK COUNT : the app's models on the real gem
D, COUNT = ARGV
%w[activesupport activemodel activerecord].each { |g| gem g, "8.1.4" }
require "active_record"; require "active_support/all"; require "sqlite3"; require "bcrypt"
CONNECT = ->(db) { ActiveRecord::Base.establish_connection(adapter: "sqlite3", database: db) }
CONNECT.("#{D}/suite.sqlite3")
left = Dir["#{D}/app/app/models/**/*.rb"].sort; dirs = "#{D}/app/app/models"
# By name as an app's autoloader does it: a class is read when it is first named.
left.each { |f| const = f.delete_prefix("#{dirs}/").delete_suffix(".rb").then { |r| File.read(f)[/^(?:class|module) ([A-Z][\w:]*)/, 1] }; Object.autoload(const.to_sym, f) if const && !const.include?("::") }
left.each { |f| begin; require f; rescue StandardError, ScriptError => e; $stderr.puts "#{File.basename f}: #{e.class} #{e.message.lines.first}"; end }
ActiveRecord::Base.connection_handler.clear_all_connections!
ARGV.replace(["rails", "#{D}/suite.sqlite3", COUNT, "#{D}/rails.json"]); load "#{__dir__}/run.rb"
