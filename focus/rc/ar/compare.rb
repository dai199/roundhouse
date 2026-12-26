# ar/compare.rb WORK : tests that answer otherwise than Rails, with the first note that differs. "reported" is one the emit warned of in the test's own file.
require "json"
d = ARGV[0]; a, b = %w[rails ours].map { |f| JSON.parse(File.read("#{d}/#{f}.json")) }; index = JSON.parse(File.read("#{d}/app/index.json"))
said = File.readlines("#{d}/emit.log").grep(/(?:warning|error)\[(?!gradual|unresolved_type|lower_residue)/).filter_map { |l| l[/ar_test(\d+)\.rb/] && [$1, l[/(?:warning|error)\[.*/].strip] }.to_h
n = Hash.new(0)
index.each_with_index do |t, i|
  r, o = a[i.to_s], b[i.to_s]; bare = ->(l) { l.to_s.sub(/ @ .*/, "") }
  k = r.last.to_s.start_with?("RAISED") ? "rails side did not run" : r == o ? "same" : said[i.to_s] ? "reported" : "DIFFERS"; n[k] += 1
  next if k == "same"
  at = (r + [nil]).zip(o || []).find_index { |x, y| x != y } || r.size
  puts "#{k} ##{i} #{t["file"]} #{t["test"]}", k.start_with?("rails") ? "    #{r.last[0, 200]}" : "    rails #{r[at].to_s[0, 170]}\n    ours  #{(o && o[at]).to_s[0, 230]}"
  puts "    said  #{said[i.to_s][0, 170]}" if k == "reported"
end
puts n
