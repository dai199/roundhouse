#!/bin/bash
# ar/run.sh BIN FILTER : Active Record's own tests, compiled for Ruby, against the same classes on the real gem (8.1.4), both on the suite's own data
A=$(cd "$(dirname "$0")" && pwd); T=${RAILS_DIR:-$HOME/workspace/rh-measure-out/rails-8.1.4}/activerecord/test; F=${RH_FIXTURE:-$HOME/workspace/rh-doc/fixtures/real-blog}
export A; BIN=$1; D=${WORK:-${TMPDIR:-/tmp}/rc-ar}; rm -rf "$D"; mkdir -p "$D"; export RBENV_VERSION=${RBENV_VERSION:-4.0.9} TZ=UTC
ruby -W0 $A/db.rb $T $D > $D/db.log 2>&1 || { tail -3 $D/db.log; exit 1; }
cp -R $F $D/app; cd $D/app; rm -rf app/models app/controllers app/views/articles app/views/comments app/jobs app/mailers app/channels test db/migrate db/seeds.rb; mkdir -p app/controllers
# The suite's own setting: no parent is required.
ruby -i -pe '$_ << "    config.active_record.belongs_to_required_by_default = false\n" if $_.include?("config.load_defaults")' config/application.rb
# An expression index is not read; it changes no answer.
grep -v company_expression_index $D/schema.rb > db/schema.rb
printf 'Rails.application.routes.draw do\nend\n' > config/routes.rb; printf 'class ApplicationController < ActionController::Base\nend\n' > app/controllers/application_controller.rb
ruby $A/models.rb $T app/models "$2" > $D/models.log || exit 1
printf 'class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n' > app/models/application_record.rb
ruby $A/convert.rb $T $D/app $D/fixtures.json "$2" || exit 1
C=$(ls app/models/ar_test*.rb | wc -l | tr -d ' ')
ruby -W0 $A/rails.rb $D $C 2> $D/rails.err || { head -3 $D/rails.err; exit 1; }
$BIN --target ruby --survey --allow-unsupported $D/app -o $D/ruby > $D/emit.log 2>&1 || { tail -3 $D/emit.log; exit 1; }
cd $D/ruby
# A test's file that is not Ruby would keep every other from loading; it alone fails.
ruby -rprism -e 'Dir["app/models/ar_test*.rb"].each { |f| r = Prism.parse_file(f); next if r.success?; warn "NOT RUBY #{f}: #{r.errors[0].message}"; File.write(f, "class ArTest#{f[/\d+/]}\n  attr_reader :notes\n  def initialize = (@notes = [])\n  def run_ar_test = raise(SyntaxError, #{("emitted: " + r.errors[0].message).inspect})\nend\n") }' 2> $D/syntax.log; cat $D/syntax.log
ruby -W0 -e 'require "/" + Dir.pwd[1..] + "/main"; CONNECT = ->(db) { SqliteAdapter.configure(db); ActiveRecord.adapter = SqliteAdapter }; load ENV["A"] + "/run.rb"' ours $D/suite.sqlite3 $C $D/ours.json 2> $D/ours.err || { head -4 $D/ours.err; exit 1; }
ruby $A/compare.rb $D
