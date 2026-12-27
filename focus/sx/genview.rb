# genview.rb EXPR APP : a template per expression, app/views/articles/x0.html.erb and on
File.readlines(ARGV[0], chomp: true).each_with_index { |e, i| File.write("#{ARGV[1]}/app/views/articles/x#{i}.html.erb", e.include?("<%") ? e + "\n" : "<%= #{e} %>\n") }
