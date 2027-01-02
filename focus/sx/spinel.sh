# spinel.sh BIN EXPR : run every expression as compiled for Spinel and compare with real Rails (run cmp.sh first: it leaves the Rails answers)
K=~/workspace/rh-measure-out/sx; D=${TMPDIR:-/tmp}/sx-work; export RBENV_VERSION=4.0.9 TZ=UTC; SP=${SPINEL:-$HOME/workspace/spinel-cur/spinel}
rm -rf $D/spinel; $1 --target spinel $D/app -o $D/spinel --allow-unsupported > $D/emit-sp.log 2>&1
ruby - $K/$2 $D/run.rb $D/spinel/sx_main.rb <<'R'
n = File.readlines(ARGV[0]).size; show = File.read(ARGV[1])[/\Adef sx_show.*?^end\n/m]
File.write(ARGV[2], "require_relative \"boot\"\n" + show + (0...n).map { |i| "begin\n  puts \"#{i}\\t\" + sx_show(Sx.x#{i}).gsub(\"\\n\", \"\\\\n\")\nrescue Exception => e\n  puts \"#{i}\\t!\" + e.class.to_s + \" \" + e.message[0, 110].gsub(\"\\n\", \" \")\nend\n" }.join)
R
cd $D/spinel && timeout 1500 $SP --defer-refusals --rbs . sx_main.rb -o sx > $D/sp.log 2>&1; echo "compile $?"; grep "spinel:" $D/sp.log | grep -v warning | tail -4 | cut -c1-300; timeout 60 ./sx > $D/sp.out 2>$D/sp.err
ruby -e 'a, b = ARGV[0, 2].map { |f| File.readlines(f, chomp: true).map { |l| l.split("\t", 2) }.select { |l| l.size == 2 }.to_h }; x = File.readlines(ARGV[2], chomp: true); n = Hash.new(0)
x.each_with_index { |e, i| r, s = a[i.to_s], b[i.to_s]; k = r == s ? "same" : s.nil? ? "NO ANSWER" : s.start_with?("!") ? "RAISES" : "SILENT"; n[k] += 1; puts "#{k}  #{e}\n    rails  #{r}\n    spinel #{s}" unless k == "same" }; puts n' $D/rails.out $D/sp.out $K/$2; head -3 $D/sp.err | cut -c1-200
