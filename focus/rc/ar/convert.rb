# ar/convert.rb AR_TEST_DIR APP FIXTURES.json FILE_FILTER : write Active Record's own tests as classes of an app, ArTestN, each with a `run`.
# An assertion becomes a note of the values it looks at. `topics(:first)` becomes a memoized `Topic.find(1)`.
require "json"; require "fileutils"; require_relative "../common"
T, app, fixtures, filter = ARGV; fixtures = JSON.parse(File.read(fixtures)); out = "#{app}/app/models"
known = Dir["#{out}/**/*.rb"].flat_map { |f| File.read(f).scan(/^(?:class|module) ([A-Z][\w:]*)/).flatten }
CORE = %w[ActiveRecord ActiveModel ActiveSupport BigDecimal Float Integer String Date Time DateTime Rational Struct Proc Array Hash Regexp Range StandardError ArgumentError NoMethodError NameError TypeError Object Symbol NilClass Set Enumerator Kernel Comparable Enumerable].freeze
DYNAMIC = %i[class_eval instance_eval define_method send public_send instance_variable_get instance_variable_set singleton_class stub stub_const assert_called assert_not_called travel_to capture_sql lease_connection connection with_connection arel_table to_sql arel connection_pool with_env_tz define_singleton_method reset_column_information object_id caller_locations async_count require silence_warnings freeze_time capture_log_output].freeze

def note(edit, n)
  line = n.location.start_line; a = n.arguments&.arguments || []; t = ->(i) { edit.text(a[i]) }
  body = n.block.is_a?(Prism::BlockNode) ? (n.block.body ? edit.text(n.block.body) : "nil") : nil
  one = ->(v) { "note(#{line}, (#{v}))" }
  case n.name
  when :assert, :assert_not then one.("#{t[0]}) ? true : (false")
  when :assert_predicate, :assert_not_predicate then one.("#{t[0]}.#{a[1].unescaped}")
  when :assert_equal, :assert_not_equal, :assert_match, :assert_no_match then "(note(#{line}, (#{t[0]})); note(#{line}, (#{t[1]})))"
  when :assert_same, :assert_not_same then one.("#{t[0]}.equal?(#{t[1]})")
  when :assert_kind_of, :assert_instance_of then one.("#{t[1]}.is_a?(#{t[0]})")
  when :assert_nil, :assert_not_nil, :assert_empty, :assert_not_empty then one.(t[0])
  when :assert_includes, :assert_not_includes then one.("#{t[0]}.include?(#{t[1]})")
  when :assert_respond_to, :assert_not_respond_to then one.("#{t[0]}.respond_to?(#{t[1]})")
  # How many queries it takes is not compared, what the block does is.
  when :assert_queries_count, :assert_no_queries, :assert_queries_match, :assert_no_queries_match, :assert_deprecated_association, :assert_not_deprecated_association, :assert_not_deprecated
    raise Skip, "assertion without a block" unless body
    "begin; #{body}; end"
  when :assert_async_equal then "nil"
  when :assert_difference, :assert_no_difference, :assert_changes, :assert_no_changes
    raise Skip, "assertion #{n.name} of several" unless body && a[0]
    look = case a[0] when Prism::StringNode then a[0].unescaped when Prism::LambdaNode then a[0].body && edit.text(a[0].body) end
    raise Skip, "assertion #{n.name} of several" unless look
    "(note(#{line}, (#{look})); #{body}; note(#{line}, (#{look})))"
  when :assert_operator, :assert_not_operator then one.("#{t[0]} #{a[1].unescaped} #{t[2]}")
  when :assert_in_delta then "(note(#{line}, (#{t[0]})); note(#{line}, (#{t[1]})))"
  when :assert_raise, :assert_raises, :assert_nothing_raised
    raise Skip, "assertion without a block" unless body
    "(begin; #{body}; note(#{line}, \"no error\"); rescue StandardError => caught; note(#{line}, caught.class.name); caught; end)"
  else raise Skip, "assertion #{n.name}"
  end
end

index = []; skipped = Hash.new(0); skips = []
Dir["#{T}/cases/**/*_test.rb"].sort.each do |file|
  rel = file.delete_prefix("#{T}/cases/"); next unless rel.match?(filter)
  src = File.read(file); classes = []; walk(Prism.parse(src).value) { |n| classes << n if n.is_a?(Prism::ClassNode) && n.superclass&.slice&.end_with?("TestCase") }
  classes.each do |klass|
    members = klass.body&.body || []
    defs = members.grep(Prism::DefNode) + members.grep(Prism::CallNode).select { |c| c.name == :private && c.arguments }.flat_map { |c| c.arguments.arguments.grep(Prism::DefNode) }
    tests = defs.select { |d| d.name.start_with?("test_") }.map { |d| [d.name.to_s, d.body] } +
            members.grep(Prism::CallNode).select { |c| c.name == :test && c.block && c.arguments.arguments[0].is_a?(Prism::StringNode) }.map { |c| ["test_" + c.arguments.arguments[0].unescaped.gsub(/\W+/, "_"), c.block.body] }
    helpers = defs.reject { |d| d.name.start_with?("test_") || %i[setup teardown run].include?(d.name) }
    constants = members.grep(Prism::ConstantWriteNode); # `def setup` or `setup do`.
    setup = (defs.find { |d| d.name == :setup } || members.grep(Prism::CallNode).find { |c| c.name == :setup && c.receiver.nil? && c.block.is_a?(Prism::BlockNode) }&.block)&.body
    tests.each do |name, body|
      i = index.size; edit = Edit.new(src); memo = {}
      begin
        raise Skip, "empty" unless body
        wanted = []; queue = [body, setup].compact
        while (node = queue.shift)
          walk(node) { |n| if n.is_a?(Prism::CallNode) && n.receiver.nil? && !wanted.include?(n.name) && (h = helpers.find { |d| d.name == n.name }) then wanted << n.name; queue << h end }
        end
        parts = helpers.select { |h| wanted.include?(h.name) }; whole = [body, setup].compact + parts; calls = []
        (whole + constants).each do |part|
          walk(part) do |n|
            raise Skip, "names #{n.slice}" if n.is_a?(Prism::ConstantReadNode) && !known.include?(n.name.to_s) && !CORE.include?(n.name.to_s) && constants.none? { |c| c.name == n.name }
            # The suite's own `setup` and `run` are above it; there is nothing above an ArTest.
            edit.put(n.location, "nil") if part.equal?(setup) && (n.is_a?(Prism::SuperNode) || n.is_a?(Prism::ForwardingSuperNode))
            raise Skip, "defines a class" if n.is_a?(Prism::ClassNode) || n.is_a?(Prism::SingletonClassNode)
            next unless n.is_a?(Prism::CallNode)
            raise Skip, "calls #{n.name}" if DYNAMIC.include?(n.name) || (n.name == :new && n.receiver&.slice == "Class")
            calls << n if n.receiver.nil? && n.name.start_with?("assert") && !wanted.include?(n.name)
            next unless n.receiver.nil? && n.arguments && fixtures.key?(n.name.to_s) && !wanted.include?(n.name)
            set = fixtures[n.name.to_s]; labels = n.arguments.arguments
            reads = labels.map do |l|
              raise Skip, "a fixture named at run time" unless l.is_a?(Prism::SymbolNode) || l.is_a?(Prism::StringNode)
              id = set["ids"][l.unescaped] or raise Skip, "a fixture without an id"
              raise Skip, "names #{set["class"]}" unless known.include?(set["class"])
              memo["#{n.name}_#{l.unescaped}"] = "#{set["class"]}.find(#{id.inspect})"; "#{n.name}_#{l.unescaped}"
            end
            edit.put(n.location, reads.size == 1 ? reads[0] : "[#{reads.join(", ")}]")
          end
        end
        calls.sort_by { |n| -n.location.start_offset }.each { |n| edit.put(n.location, note(edit, n)) }
        code = +"class ArTest#{i}\n  attr_reader :notes\n\n"
        constants.each { |c| code << "  #{edit.text(c)}\n" }
        code << "  def initialize\n    @notes = []\n  end\n\n  def note(line, value)\n    @notes << [line, value]\n    value\n  end\n\n  def run_ar_test\n    #{setup ? edit.body(setup) : ""}\n    #{edit.body(body)}\n    nil\n  end\n"
        memo.each { |m, read| code << "\n  def #{m}\n    @#{m} ||= #{read}\n  end\n" }
        parts.each { |h| code << "\n  #{edit.text(h)}\n" }
        code << "end\n"
        raise Skip, "does not parse" unless Prism.parse(code).success?
        File.write("#{out}/ar_test#{i}.rb", code); index << { "file" => rel, "test" => name }
      rescue Skip => e
        skipped[e.message] += 1; skips << "#{rel} #{name}: #{e.message}"
      end
    end
  end
end
File.write("#{app}/index.json", JSON.generate(index)); File.write("#{app}/skips.txt", skips.join("\n"))
abort "no test matches #{filter}" if index.empty?
warn "#{index.size} tests written, #{skipped.values.sum} left: #{skipped.sort_by { |_, v| -v }.first(16).to_h}"
