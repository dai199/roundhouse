# told.rb WORK : of the tests that differ, which had their declaration named by a diagnostic (told), and which were dropped without a word (silent)
d = ARGV[0]; out = File.read(ARGV[1])
said = Hash.new { |h, k| h[k] = [] }
File.readlines("#{d}/emit.log").each { |l| said[$1.to_i] << $2.strip if l =~ /models\/(?:topic|person|reply)(\d+)\.rb:\d+:\d+: (.*)/ && !$2.include?("gradual_untyped") }
g = Hash.new { |h, k| h[k] = [] }
out.scan(/^(?:DIFFERS|reported) #(\d+) \S+ (\S+)/) { |i, t| i = i.to_i; decl = Dir["#{d}/tests/app/models/{topic,person,reply}#{i}.rb"].flat_map { |f| File.readlines(f).grep(/^  (validates?|before_|after_)/).last(2) }.map(&:strip).reject { |l| l.include?("perform_after") }.join(" ; "); g[said[i].empty? ? "SILENT" : "told"] << "##{i} #{decl[0, 125]}#{said[i].empty? ? "" : "\n        " + said[i].first[0, 150]}" }
g.each { |k, v| puts "== #{k} #{v.size}", v }
