//! Controllers that read what `render`, `redirect_to`, `head` and `respond_to` answer. Shared by
//! `emit_and_run::response_values` (ruby) and `spinel_toolchain::response_values`.

use super::emit_and_run;

const GUARDS: &str = r##"module Guards
  extend ActiveSupport::Concern

  def concern_stop
    redirect_to "/articles", alert: "no" if params[:stop] == "1"
  end
end
"##;

const BASE: &str = r##"class GuardedController < ApplicationController
  include Guards

  private

  def redirect_stop
    redirect_to "/articles" if params[:stop] == "1"
  end

  def render_stop
    render plain: "stopped", status: :forbidden if params[:stop] == "1"
  end

  def head_stop
    return head(:gone) if params[:stop] == "1"
    nil
  end

  def nested_stop = redirect_stop

  def format_stop
    return unless params[:stop] == "1"
    respond_to { |format| format.html { render plain: "chosen" } }
  end
end
"##;

const NOTES: &str = r##"class NotesController < GuardedController
  def redirects
    return if redirect_stop
    render plain: "went on"
  end

  def renders
    render plain: "went on" unless render_stop
  end

  def heads
    return if head_stop
    render plain: "went on"
  end

  def nests
    return if nested_stop
    render plain: "went on"
  end

  def concerns
    return if concern_stop
    render plain: "went on"
  end

  def formats
    return if format_stop
    render plain: "went on"
  end

  def length
    body = save_note
    response.headers["X-Value"] = "#{body.length} bytes"
  end

  def moved
    value = redirect_to("/articles", status: :see_other)
    response.headers["X-Value"] = "#{value + 1}"
  end

  private

  def save_note
    render plain: "saved"
  end
end
"##;

pub const ACTIONS: &[&str] = &["redirects", "renders", "heads", "nests", "concerns", "formats", "length", "moved"];

/// What Rails 8.1.4 answers: the action, `params[:stop]`, the status, the body (nil: a redirect's) and `X-Value`.
pub const ANSWERS: &str = r##"[
  [:redirects, "0", 200, "went on", nil], [:redirects, "1", 302, nil, nil],
  [:renders, "0", 200, "went on", nil], [:renders, "1", 403, "stopped", nil],
  [:heads, "0", 200, "went on", nil], [:heads, "1", 410, "", nil],
  [:nests, "0", 200, "went on", nil], [:nests, "1", 302, nil, nil],
  [:concerns, "0", 200, "went on", nil], [:concerns, "1", 302, nil, nil],
  [:formats, "0", 200, "went on", nil], [:formats, "1", 200, "chosen", nil],
  [:length, "0", 200, "saved", "5 bytes"], [:moved, "0", 303, nil, "304"]
]"##;

pub fn app() -> emit_and_run::Overlay {
    let routes: String = ACTIONS.iter().map(|a| format!("  get \"/notes/{a}\", to: \"notes#{a}\"\n")).collect();
    emit_and_run::real_blog()
        .write("app/controllers/concerns/guards.rb", GUARDS)
        .write("app/controllers/guarded_controller.rb", BASE)
        .write("app/controllers/notes_controller.rb", NOTES)
        .edit("config/routes.rb", "  root \"articles#index\"\n", &format!("  root \"articles#index\"\n{routes}"))
}
