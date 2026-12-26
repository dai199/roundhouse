# models.rb AR_TEST_DIR OUT SEED… : the suite's models the seeds reach, one class a file as an app has them. Both sides load these files.
require "prism"; require "fileutils"; require "set"
T, out, filter = ARGV
# The models the chosen test files ask for, and every model one of those names.
seeds = Dir["#{T}/cases/**/*_test.rb"].select { |f| f.delete_prefix("#{T}/cases/").match?(filter) }.flat_map { |f| File.read(f).scan(%r{^require "models/([\w/]+)"}).flatten }.uniq
 FileUtils.mkdir_p(out); seen = Set.new; queue = seeds.dup
under = ->(n) { n.gsub("::", "/").gsub(/([a-z\d])([A-Z])/, '\1_\2').downcase }
# What no app writes in a model: hooks counting for one test, connection settings, a class built at run time.
DROP = %w[class_eval instance_eval establish_connection attr_accessor_with_default ignore_tables].freeze
written = []; classes = {}
until queue.empty?
  m = queue.shift; path = "#{T}/models/#{m}.rb"
  next if !seen.add?(m) || !File.exist?(path)
  root = Prism.parse(File.read(path)).value
  root.statements.body.each do |n|
    case n
    when Prism::CallNode
      queue << $1 if n.name == :require && n.slice =~ %r{models/([\w/]+)}
    when Prism::ClassNode, Prism::ModuleNode
      next if n.is_a?(Prism::ModuleNode) && n.body&.body&.any? { |c| c.is_a?(Prism::ClassNode) } && !n.slice.include?("extend ActiveSupport::Concern")
      name = n.constant_path.slice; text = n.slice.gsub(/^\s*require(_relative)?\b.*$/, "")
      queue.concat(text.scan(/^\s*(?:has_\w+|belongs_to)\s+:(\w+)/).flatten.flat_map { |a| [a, a.sub(/ies$/, "y"), a.sub(/s$/, "")] })
      queue.concat(text.scan(/class_name: "(\w+)"/).flatten.map(&under))
      (Prism.parse(text).value.statements.body[0].body&.body || []).reverse_each do |c|
        next unless c.is_a?(Prism::CallNode) && DROP.include?(c.name.to_s)
        text = text.b; text[c.location.start_offset...c.location.end_offset] = ""; text.force_encoding("UTF-8")
      end
      # A second file that opens the class adds to it.
      (classes[name] ||= []) << text; written << name
    end
  end
end
classes.each { |name, texts| File.write("#{out}/#{under.(name)}.rb".tap { |f| FileUtils.mkdir_p(File.dirname(f)) }, texts.join("\n\n") + "\n") }
puts written.uniq.size, written.uniq.join(" ")
