# ar/why.rb OUT… : the tests that differ without a word, by what went wrong, most first
g = Hash.new { |h, k| h[k] = [] }
ARGV.each { |f| File.read(f).scrub.scan(/^DIFFERS #(\d+) (\S+) (\S+)\n    rails (.*)\n    ours  (.*)/) { |i, file, t, r, o|
  k = o =~ /RAISED (.*?)(?: @ (.*))?$/ ? $1.sub(/for (?:an instance of|class) (?:ArTest\d+|\S+)/) { |m| m =~ /Relation|ArTest/ ? m.sub(/\d+/, "") : "for a model" }.gsub(/\d+/, "N")[0, 120] : "ANSWER"
  g[k] << (k == "ANSWER" ? "#{file} #{t}\n        rails #{r[0, 130]}\n        ours  #{o[0, 130]}" : t) } }
g.sort_by { |k, v| k == "ANSWER" ? 1 : -v.size }.each { |k, v| puts "#{v.size}  #{k}", k == "ANSWER" ? v.map { |x| "    #{x}" } : "      #{v.first(3).join(", ")}" }
