#!/bin/bash
# run.sh BIN FILTER : Active Model's own tests, compiled for Ruby, against the same classes on the real gem (8.1.4)
B=~/workspace/rh-measure-out/rails-compiled; R=${RAILS_DIR:-$HOME/workspace/rh-measure-out/rails-8.1.4}; F=${RH_FIXTURE:-$HOME/workspace/rh-doc/fixtures/real-blog}
D=${TMPDIR:-/tmp}/rc-work$LEGACY; rm -rf $D; mkdir -p $D; export RBENV_VERSION=${RBENV_VERSION:-4.0.9} TZ=UTC
cp -R $F $D/app; ruby $B/convert.rb $R $D/tests "$2" || exit 1; cp $B/support/*.rb $D/tests/app/models/; cp $D/tests/app/models/*.rb $D/app/app/models/
ruby -W0 -e 'gem "activemodel","8.1.4"; require "active_model"; require "active_support/all"; f = Dir["#{ARGV[0]}/app/models/*.rb"]; f.sort_by { |x| x.include?("validator") ? 0 : 1 }.each { |x| begin; load x; rescue StandardError => e; warn "#{File.basename(x)}: #{e.message.lines.first}"; end }; load "#{ARGV[0]}/run.rb"' $D/tests > $D/rails.json 2> $D/rails.err || { head -3 $D/rails.err; exit 1; }
$1 --target ruby $D/app -o $D/ruby --allow-unsupported > $D/emit.log 2>&1
(cd $D/ruby; ruby -W0 -e 'require "/" + Dir.pwd[1..] + "/main"; Main.configure_default_adapter!; Dir["app/models/*.rb"].each { |x| require "/" + File.expand_path(x)[1..] }; load ARGV[0]' $D/tests/run.rb > $D/ours.json 2> $D/ours.err) || head -3 $D/ours.err
ruby $B/compare.rb $D
