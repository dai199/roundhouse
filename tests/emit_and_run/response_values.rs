//! #991: `render`, `redirect_to`, `head` and `respond_to` answer a value in Rails. The runtime's answer nil, so
//! `return if redirect_stop` went on and rendered over the redirect, and `save_note.length` was refused.

use super::emit_and_run;
use super::response_values_app::{app, ANSWERS};
use roundhouse::project::BuildTarget;

#[test]
fn a_response_call_answers_as_rails_does() {
    app()
        .run_ruby(&format!(
            r##"{ANSWERS}.each do |action, stop, status, text, value|
  got, headers, body = Main.run_rack(
    "REQUEST_METHOD" => "GET", "PATH_INFO" => "/notes/#{{action}}", "QUERY_STRING" => "stop=#{{stop}}",
    "HTTP_HOST" => "localhost", "rack.input" => StringIO.new("")
  )
  sent = +""
  body.each {{ |part| sent << part }}
  read = headers.to_h.find {{ |name, _| name.to_s.downcase == "x-value" }}&.last
  raise "#{{action}} #{{stop}}: #{{got}} #{{sent}} #{{read.inspect}}" unless got == status && (text.nil? || sent == text) && read == value
end
"##
        ))
        .assert_passes();
}

/// The value costs a method nothing until something reads it.
#[test]
fn a_response_nothing_reads_stays_as_written() {
    let (emitted, errors) = emit_and_run::real_blog()
        .write(
            "app/controllers/notes_controller.rb",
            "class NotesController < ApplicationController\n  before_action :stop\n\n  def create\n    redirect_to(\"/\") and return if params[:x]\n    finish\n  end\n\n  private\n\n  def stop\n    head :forbidden if params[:y]\n  end\n\n  def finish\n    render plain: \"done\"\n  end\nend\n",
        )
        .emit(BuildTarget::Ruby);
    assert!(errors.is_empty(), "{errors:#?}");
    let notes = std::fs::read_to_string(emitted.join("app/controllers/notes_controller.rb")).expect("emitted controller");
    assert!(notes.contains("  def finish\n    render(\"done\", content_type: \"text/plain\")\n  end\n"), "{notes}");
    assert!(!notes.contains("__rh_response_body") && !notes.contains("302") && !notes.contains("true"), "{notes}");
}

/// The status is only known as it runs, so the nil is reported rather than answered in silence.
#[test]
fn a_redirect_value_not_known_here_is_reported() {
    let warnings = emit_and_run::real_blog()
        .write(
            "app/controllers/notes_controller.rb",
            "class NotesController < ApplicationController\n  def create\n    code = redirect_to(\"/\", status: params[:code].to_i)\n    logger.info(code.inspect)\n  end\nend\n",
        )
        .ingest_warnings();
    assert!(warnings.iter().any(|w| w.contains("the value of `redirect_to` is read here")), "{warnings:#?}");
}

/// A String key is a query parameter to `url_for`, not the status.
#[test]
fn a_redirect_reads_its_status_from_the_symbol_key_alone() {
    let (emitted, errors) = emit_and_run::real_blog()
        .write(
            "app/controllers/notes_controller.rb",
            "class NotesController < ApplicationController\n  def create\n    code = redirect_to(\"/\", \"page\" => 301)\n    logger.info(code.inspect)\n  end\nend\n",
        )
        .emit(BuildTarget::Ruby);
    let notes = std::fs::read_to_string(emitted.join("app/controllers/notes_controller.rb")).expect("emitted controller");
    assert!(errors.is_empty() && notes.contains("302"), "{errors:#?}\n{notes}");
}
