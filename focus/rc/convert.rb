# convert.rb RAILS_DIR OUT FILE_FILTER : write Active Model's own tests as an app's classes, one model and one test class for each test.
# A class macro called in a test (`Topic.validates_length_of …`) becomes that test's own model's declaration; an assertion becomes the value it looks at.
require "prism"; require "fileutils"; require "json"
rails, out, filter = ARGV; here = __dir__
models = Dir["#{here}/models/*.rb"].to_h { |f| [File.basename(f, ".rb").split("_").map(&:capitalize).join, File.read(f)] }
MACRO = /\Avalidate(s|s_\w+)?\z|\A(before|after)_validation\z/
DYNAMIC = %i[class_eval instance_eval define_method send public_send instance_variable_get instance_variable_set singleton_class validators validators_on attribute_method? stub assert_called travel_to].freeze
require_relative "common"

def assertion(edit, n, line)
  a = n.arguments&.arguments || []; t = ->(i) { edit.text(a[i]) }
  block = n.block && (n.block.body ? edit.text(n.block.body) : "nil")
  note = ->(v) { "note(#{line}, (#{v}))" }
  case n.name
  when :assert then note.("#{t[0]}) ? true : (false")
  when :assert_not then note.("#{t[0]}) ? true : (false")
  when :assert_predicate, :assert_not_predicate then note.("#{t[0]}.#{a[1].unescaped}")
  when :assert_equal, :assert_not_equal, :assert_same, :assert_kind_of, :assert_instance_of then note.(t[1])
  when :assert_nil, :assert_not_nil, :assert_empty, :assert_not_empty then note.(t[0])
  when :assert_includes, :assert_not_includes then note.("#{t[0]}.include?(#{t[1]})")
  when :assert_match, :assert_no_match then note.(t[1])
  when :assert_raise, :assert_raises, :assert_nothing_raised
    raise Skip, "assertion without a block" unless block
    "(begin; #{block}; note(#{line}, \"no error\"); rescue StandardError => caught; note(#{line}, caught.class.name + \": \" + caught.message); caught; end)"
  else raise Skip, "assertion #{n.name}"
  end
end

app = File.join(out, "app/models"); FileUtils.mkdir_p(app); index = []; skipped = Hash.new(0); skips = []
Dir["#{rails}/activemodel/test/cases/**/*_test.rb"].sort.each do |file|
  rel = file.delete_prefix("#{rails}/activemodel/test/cases/"); next unless rel.match?(filter)
  src = File.read(file); tree = Prism.parse(src).value
  klass = nil; walk(tree) { |n| klass ||= n if n.is_a?(Prism::ClassNode) && n.superclass&.slice&.end_with?("TestCase") }
  next unless klass
  members = klass.body.body
  defs = members.grep(Prism::DefNode) + members.grep(Prism::CallNode).select { |c| c.name == :private && c.arguments }.flat_map { |c| c.arguments.arguments.grep(Prism::DefNode) }
  tests = defs.select { |d| d.name.start_with?("test_") }.map { |d| [d.name.to_s, d.body, d] } +
          members.grep(Prism::CallNode).select { |c| c.name == :test && c.block }.map { |c| ["test_" + c.arguments.arguments[0].unescaped.gsub(/\W+/, "_"), c.block.body, c] }
  helpers = defs.reject { |d| d.name.start_with?("test_") || %i[setup teardown].include?(d.name) }
  constants = members.grep(Prism::ConstantWriteNode)
  # Validators the test class defines are the app's own classes, under the names they have.
  nested = members.grep(Prism::ClassNode).select { |c| c.superclass&.slice&.match?(/Validator\z/) }
  shared = nested.map { |c| c.constant_path.slice }
  constants, own = constants.partition { |c| nested.none? { |n| n.slice.match?(/\b#{c.name}\b/) } }
  nested.each { |c| File.write("#{app}/#{c.constant_path.slice.gsub(/(?<=[a-z])(?=[A-Z])/, "_").downcase}.rb", own.map { |o| "#{o.slice} unless defined?(#{o.name})\n" }.join + c.slice + "\n") }
  shared.concat(own.map { |o| o.name.to_s })
  setup = defs.find { |d| d.name == :setup }&.body
  tests.each do |name, body, _|
    i = index.size
    begin
      raise Skip, "empty" unless body
      statements = (body.is_a?(Prism::StatementsNode) ? body : body.statements).body
      moved = Hash.new { |h, k| h[k] = [] }; edit = Edit.new(src); used = {}
      reach = helpers.map(&:name); wanted = []; queue = [body, setup].compact
      while (node = queue.shift)
        walk(node) { |n| if n.is_a?(Prism::CallNode) && n.receiver.nil? && reach.include?(n.name) && !wanted.include?(n.name) then wanted << n.name; queue << helpers.find { |h| h.name == n.name } end }
      end
      parts = helpers.select { |h| wanted.include?(h.name) }
      top = statements.select { |s| s.is_a?(Prism::CallNode) && s.receiver.is_a?(Prism::ConstantReadNode) && models.key?(s.receiver.name.to_s) && s.name.match?(MACRO) }
      ([body, setup].compact + parts + constants).each do |part|
        walk(part) do |n|
          raise Skip, "names #{n.name}" if n.is_a?(Prism::ConstantReadNode) && !models.key?(n.name.to_s) && !%w[ActiveModel BigDecimal Float Integer String Date Time DateTime Rational Struct Proc Array Hash Regexp Range StandardError ArgumentError Object Comparable Symbol NilClass].include?(n.name.to_s) && constants.none? { |c| c.name == n.name } && !shared.include?(n.name.to_s)
          raise Skip, "calls #{n.name}" if n.is_a?(Prism::CallNode) && (DYNAMIC.include?(n.name) || (n.name == :new && n.receiver&.slice == "Class"))
          raise Skip, "declares in a block" if n.is_a?(Prism::CallNode) && n.receiver.is_a?(Prism::ConstantReadNode) && n.name.match?(MACRO) && !top.include?(n)
          if n.is_a?(Prism::ConstantReadNode) && models.key?(n.name.to_s) then used[n.name.to_s] = true; edit.put(n.location, "#{n.name}#{i}") end
        end
      end
      # A local a declaration reads is written into it, as the class body has none of the test's.
      top.each do |s|
        own = []; walk(s) { |n| own.concat(n.locals) if n.is_a?(Prism::BlockNode) || n.is_a?(Prism::LambdaNode) }
        walk(s) do |n|
          next unless n.is_a?(Prism::LocalVariableReadNode) && !own.include?(n.name)
          writes = []; walk(body) { |w| writes << w if w.is_a?(Prism::LocalVariableWriteNode) && w.name == n.name }
          raise Skip, "declares with a local" unless writes.size == 1
          edit.put(n.location, "(#{writes[0].value.slice})")
        end
      end
      # Every test has classes of its own, so there is nothing to clear.
      [body, setup].compact.each { |p| walk(p) { |n| edit.put(n.location, "nil") if n.is_a?(Prism::CallNode) && n.name == :clear_validators! } }
      # Inner assertions first, so an outer one takes their text.
      calls = []; ([body, setup].compact + parts).each { |p| walk(p) { |n| calls << n if n.is_a?(Prism::CallNode) && n.receiver.nil? && n.name.start_with?("assert") && !reach.include?(n.name) } }
      calls.sort_by { |n| -n.location.start_offset }.each { |n| edit.put(n.location, assertion(edit, n, n.location.start_line)) }
      top.each { |s| moved[s.receiver.name.to_s] << [s.location.start_offset, s] }
      # `validates_length_of :a, is: 5` is `validates :a, length: { is: 5 }`, the form apps write. LEGACY=1 keeps it.
      modern = lambda do |s|
        kind = s.name[/\Avalidates_(\w+)_of\z/, 1]
        next edit.inside(s).sub(/\A[A-Z]\w*\./, "") if kind.nil? || ENV["LEGACY"]
        raise Skip, "a block given to a macro" if s.block
        given = s.arguments.arguments; options = given.last.is_a?(Prism::KeywordHashNode) ? given.last : nil
        names = given - [options]
        raise Skip, "names given as a list" if names.any? { |a| a.is_a?(Prism::ArrayNode) || a.is_a?(Prism::SplatNode) }
        "validates #{names.map { |a| edit.text(a) }.join(", ")}, #{kind == "size" ? "length" : kind}: #{options ? "{ #{edit.text(options)} }" : "true"}"
      end
      declarations = moved.transform_values { |list| list.map { |_, s| "  " + modern.(s) } }
      top.each { |s| edit.put(s.location, "") }
      used.each_key { |m| File.write("#{app}/#{m.downcase}#{i}.rb", models[m].sub("class #{m}", "class #{m}#{i}").sub(/^end\s*\z/, "#{declarations.fetch(m, []).join("\n")}\nend\n")) }
      code = +"class AmTest#{i}\n"
      constants.each { |c| code << "  #{edit.text(c)}\n" }
      code << "  def initialize\n    @notes = []\n  end\n\n  def note(line, value)\n    @notes << \"\#{line} \#{value.inspect}\"\n    value\n  end\n\n  def run\n    #{setup ? edit.body(setup) : ""}\n    #{edit.body(body)}\n    @notes\n  end\n"
      parts.each { |h| code << "\n  #{edit.text(h)}\n" }
      code << "end\n"
      raise Skip, "does not parse" unless Prism.parse(code).success?
      File.write("#{app}/am_test#{i}.rb", code); index << { "file" => rel, "test" => name }
    rescue Skip => e
      skipped[e.message] += 1; skips << "#{rel} #{name}: #{e.message}"
      Dir["#{app}/{#{models.keys.map(&:downcase).join(",")}}#{i}.rb"].each { |f| File.delete(f) }
    end
  end
end
File.write("#{out}/index.json", JSON.generate(index)); File.write("#{out}/skips.txt", skips.join("\n"))
File.write("#{out}/run.rb", "out = {}\n" + index.each_index.map { |i| "out[#{i}] = begin; AmTest#{i}.new.run; rescue StandardError => e; [\"RAISED \" + e.class.name + \": \" + e.message.lines.first.to_s.strip]; end\n" }.join + "require \"json\"; puts JSON.generate(out)\n")
abort "no test matches #{filter}" if index.empty? && skips.empty?
warn "#{index.size} tests written, #{skipped.values.sum} left: #{skipped.sort_by { |_, v| -v }.first(14).to_h}"
