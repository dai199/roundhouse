# compare.rb WORK : one line for each test that answers otherwise; "reported" is one the emit for Ruby warns of
require "json"
d = ARGV[0]; a, b = %w[rails ours].map { |f| JSON.parse(File.read("#{d}/#{f}.json")) }; index = JSON.parse(File.read("#{d}/tests/index.json"))
# From the emit for Ruby: a plain `check` speaks for every target, and lists as unsupported what Ruby has.
reported = File.readlines("#{d}/emit.log").grep(/(?:warning|error)\[(?!gradual)/).filter_map { |l| l[/models\/(?:am_test|topic|person|reply)(\d+)\.rb:.*/] && [$1, l[/(?:warning|error)\[.*/].strip] }.to_h
n = Hash.new(0)
index.each_with_index do |t, i|
  r, o = a[i.to_s], b[i.to_s]; k = r.any? { |l| l.start_with?("RAISED") } ? "rails side did not run" : r == o ? "same" : reported[i.to_s] ? "reported" : "DIFFERS"; n[k] += 1
  next if k == "same"
  (puts "#{k} ##{i} #{t["file"]} #{t["test"]} #{r.last[0, 140]}"; next) if k.start_with?("rails")
  at = (r + [nil]).zip(o || []).find_index { |x, y| x != y } || 0
  puts "#{k} ##{i} #{t["file"]} #{t["test"]}", k == "reported" ? "    #{reported[i.to_s][0, 170]}" : "    rails #{r[at].to_s[0, 150]}\n    ours  #{o && o[at].to_s[0, 150]}"
end
puts n
