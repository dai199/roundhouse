# gen.rb EXPR MODEL RUN : a class with one method per expression, and a script printing what each answers
ex = File.readlines(ARGV[0], chomp: true)
File.write(ARGV[1], "class Sx\n" + ex.each_with_index.map { |e, i| "  def self.x#{i}\n    #{e}\n  end\n" }.join + "end\n")
File.write(ARGV[2], <<~'R' + "SX_COUNT = #{ex.size}\n" + <<~'T')
  def sx_show(v)
    case v
    when String then String.new(v).inspect
    when Range then "#{sx_show(v.begin)}#{v.exclude_end? ? "..." : ".."}#{sx_show(v.end)}"
    when Array then "[#{v.map { |x| sx_show(x) }.join(", ")}]"
    when nil, true, false, Numeric, Symbol, Hash, Module then v.inspect
    else
      if v.respond_to?(:usec) then v.strftime("%F %T.%6N %z")
      elsif v.respond_to?(:strftime) then v.strftime("%F") + " date"
      else v.inspect
      end
    end
  end
R
  SX_COUNT.times do |i|
    puts "#{i}\t#{sx_show(Sx.public_send("x#{i}")).gsub("\n", "\\n")}"
  rescue Exception => e
    puts "#{i}\t!#{e.class} #{e.message[0, 90].gsub("\n", " ")}"
  end
T
