# ar/run.rb SIDE DB COUNT OUT : each ArTestN in a process of its own, on a copy of the database, so none sees another's writes. The caller has loaded the classes.
require "json"; require "fileutils"; require "tmpdir"; require "timeout"
def described(v, depth = 0)
  return "…" if depth > 6
  case v
  when nil, true, false, Integer, Symbol, String then v.inspect
  when Float, BigDecimal then "#{v.class} #{v.to_s}"
  when Time, DateTime then v.to_time.utc.strftime("time %F %T.%6N")
  when Date then "date #{v}"
  when Module then v.name.to_s
  when Hash then "{" + v.map { |k, x| "#{described(k, depth + 1)} => #{described(x, depth + 1)}" }.join(", ") + "}"
  when Exception then v.class.name
  else
    if v.class.respond_to?(:table_name) then "#{v.class.name}##{v.id.inspect}"
    elsif defined?(ActiveSupport::TimeWithZone) && ActiveSupport::TimeWithZone === v then v.to_time.utc.strftime("time %F %T.%6N")
    elsif v.respond_to?(:to_a) then "[" + v.to_a.map { |x| described(x, depth + 1) }.join(", ") + "]"
    else v.class.name.to_s end
  end
rescue StandardError => e
  "describing raised #{e.class.name}"
end
side, db, count, out = ARGV; answers = {}
Dir.mktmpdir do |dir|
  (0...count.to_i).each_slice(4) do |slice|
    slice.map do |i|
      copy = "#{dir}/#{i}.sqlite3"; FileUtils.cp(db, copy); r, w = IO.pipe
      pid = fork do
        r.close; $stdout.reopen(File::NULL); $stderr.reopen(File::NULL); notes = []; test = nil
        begin
          CONNECT.(copy); test = Object.const_get("ArTest#{i}").new
          Timeout.timeout(15) { test.run_ar_test }
          notes = test.notes.map { |l, v| "#{l} #{described(v)}" }
        rescue Exception => e
          notes = (test ? test.notes : []).map { |l, v| "#{l} #{described(v)}" } << "RAISED #{e.class.name}: #{e.message.lines.first.to_s.strip[0, 200]} @ #{e.backtrace&.first.to_s.split("/").last(2).join("/")}"
        end
        w.write JSON.generate(notes.map { |s| s.dup.force_encoding("UTF-8").scrub }); w.close; exit!(0)
      end
      w.close; [i, pid, r, copy]
    end.each { |i, pid, r, copy| text = r.read; Process.wait(pid); answers[i] = text.empty? ? ["RAISED process died"] : JSON.parse(text); FileUtils.rm_f(copy) }
  end
end
File.write(out, JSON.generate(answers))
