require Dir.pwd + "/main"; Main.configure_default_adapter!
t = Article.create!(title: "A <b> & c", body: "Long enough a body", created_at: Time.utc(2026, 1, 2, 3, 4, 5), updated_at: Time.utc(2026, 1, 2, 3, 4, 5))
File.readlines(ARGV[0], chomp: true).each_index do |i|
  puts "#{i}\t#{Views::Articles.public_send("x#{i}", t).to_s.gsub("\n", "\\n")}"
rescue Exception => x
  puts "#{i}\t!#{x.class} #{x.message[0, 110].gsub("\n", " ")}"
end
