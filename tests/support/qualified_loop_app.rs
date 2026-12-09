//! A `define_method` loop over a constant another class body assigns, named by its qualified path
//! (mission_control-jobs' `ActiveJob::JobsRelation::STATUSES.each do |status| define_method "#{status}?"`).
//! Shared by `emit_and_run::qualified_loop_constant` (ruby) and `spinel_toolchain::qualified_loop_constant`.

use super::emit_and_run;

pub const LIST: &str = "class StatusList\n  STATUSES = %i[pending failed]\nend\n";
const PROXY: &str = "class StatusProxy\n  attr_accessor :status\n\n  StatusList::STATUSES.each do |status|\n    define_method \"#{status}?\" do\n      self.status == status\n    end\n  end\nend\n";
pub const SCRIPT: &str = "p = StatusProxy.new\np.status = :failed\ngot = [p.pending?, p.failed?]\nraise \"got #{got.inspect}\" unless got == [false, true]\nputs \"qualified loop passed\"\n";

pub fn app(list: &str) -> emit_and_run::Overlay {
    emit_and_run::real_blog().write("app/models/status_list.rb", list).write("app/models/status_proxy.rb", PROXY)
}
