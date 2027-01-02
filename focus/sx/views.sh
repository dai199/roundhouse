# views.sh BIN EXPR : write every line as a template `<%= line %>`, render it with Action View 8.1.4 and as compiled for Ruby, and print the ones that differ
K=$PWD/focus/sx; D=${TMPDIR:-/tmp}/sxv-work; mkdir -p $D; export RBENV_VERSION=4.0.9 TZ=UTC RAILS_ENV=test
rm -rf $D/app $D/ruby; cp -R $PWD/fixtures/real-blog $D/app; ruby $K/genview.rb $K/$2 $D/app || exit 1
ruby -W0 $K/railsview.rb $K/$2 > $D/rails.out 2> $D/rails.err
$1 check $D/app 2>&1 | grep -oE "articles/x[0-9]+\.html\.erb:[0-9]+:[0-9]+: error.*" | sed -E 's#articles/x([0-9]+)\.[^ ]*: #\1	#' > $D/diag
$1 --target ruby $D/app -o $D/ruby --allow-unsupported > $D/emit.log 2>&1
(cd $D/ruby; ruby -W0 $K/oursview.rb $K/$2 > $D/ours.out 2> $D/ours.err)
ruby -r $K/canon.rb -e 'a, b = ARGV[0, 2].map { |f| File.readlines(f, chomp: true).to_h { |l| l.split("\t", 2) } }; d = File.readlines(ARGV[3], chomp: true).group_by { |l| l.to_i }; n = Hash.new(0)
File.readlines(ARGV[2], chomp: true).each_with_index { |e, i| r, o = a[i.to_s], b[i.to_s]; k = canon(r) == canon(o) ? "same" : d[i] ? "REPORTED" : o.nil? ? "NO ANSWER" : o.start_with?("!") ? (r.to_s.start_with?("!") ? "BOTH RAISE" : "RAISES") : "SILENT"; n[k] += 1; next if k == "same" || k == "BOTH RAISE"; puts "#{k}  #{e}\n    rails #{r}\n    ours  #{k == "REPORTED" ? d[i][0].split("\t")[1] : o}" }; puts n' $D/rails.out $D/ours.out $K/$2 $D/diag; head -2 $D/rails.err $D/ours.err | cut -c1-300
