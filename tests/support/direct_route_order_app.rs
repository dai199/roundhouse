//! A `direct` helper beside the route of its name, in both orders (#1585): Rails keeps the later definition. The answers
//! are Rails 8.1.4's.

use super::emit_and_run;

const ROUTES: &str = "  resources :widgets, only: [:index, :show]\n";
const DIRECT: &str = "  direct :widgets do |options|\n    \"/first\"\n  end\n  direct :widgets do |options|\n    \"/custom\"\n  end\n  direct :widget do |widget, options|\n    \"/c/#{widget}\"\n  end\n";

pub const SCRIPT: &str = r#"
require_relative "app/controllers/widgets_controller"
controller = WidgetsController.new
controller.process_action(:index)
puts controller.body
"#;

pub const DIRECT_LAST: &str = "/custom /c/5 /custom";
pub const ROUTE_LAST: &str = "/widgets /widgets/5 /widgets?page=2";

pub fn app(direct_last: bool) -> emit_and_run::Overlay {
    let body = if direct_last { format!("{ROUTES}{DIRECT}") } else { format!("{DIRECT}{ROUTES}") };
    emit_and_run::empty_app()
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::Base\nend\n")
        .write("db/schema.rb", "ActiveRecord::Schema.define do\n  create_table \"widgets\", force: :cascade do |t|\n    t.string \"name\"\n  end\nend\n")
        .write("config/routes.rb", &format!("Rails.application.routes.draw do\n{body}end\n"))
        .write(
            "app/controllers/widgets_controller.rb",
            "class WidgetsController < ApplicationController\n  def index\n    render plain: widgets_path + \" \" + widget_path(5) + \" \" + widgets_path(page: 2)\n  end\n\n  def show\n    render plain: \"shown\"\n  end\nend\n",
        )
}
