//! A view's `<% begin %>`, `<% loop do %>` and `<% catch %>`: what stands inside is written. The answers are Rails 8.1.4.1's.
//! Shared with the Spinel lane.

use super::emit_and_run;

pub const TEST: &str = "test/controllers/shapes_controller_test.rb";

/// Each action, its template and the page.
const PAGES: &[(&str, &str, &str)] = &[
    ("kept", r####"<% begin %><p>in</p><%= 1 + 1 %><% rescue ZeroDivisionError %>bad<% end %>end"####, r####"<p>in</p>2end"####),
    ("raised", r####"<% begin %>x<%= 1 / @zero %>y<% rescue ZeroDivisionError => e %>bad <%= e.message %><% end %>end"####, r####"xbad divided by 0end"####),
    ("clauses", r####"<% begin %><%= Integer(@word) %><% rescue ZeroDivisionError %>zero<% rescue ArgumentError, TypeError => e %><%= e.class %><% else %>none<% ensure %>!<% end %>"####, r####"ArgumentError!"####),
    ("else_ran", r####"<% begin %>ok<% rescue ArgumentError %>r<% else %>else<% end %>"####, r####"okelse"####),
    ("in_a_loop", r####"<% @words.each do |x| %><% begin %><%= Integer(x) %><% rescue ArgumentError %><% next if x == "z" %>[<%= x %>]<% end %><% end %>"####, r####"[a]1[c]"####),
    ("looped", r####"<% i = 0 %><% loop do %><% i += 1 %><% break if i > 3 %><%= i %><% end %>"####, r####"123"####),
    ("retried", r####"<% i = 0 %><% begin %><% i += 1 %>[<%= 10 / (i - 1) %>]<% rescue ZeroDivisionError %><% retry if i < 2 %>gave up<% end %>"####, r####"[[10]"####),
    ("beside_an_ivar", r####"<% begin %><%= Integer(@word) %><% rescue ArgumentError => e %><%= e.class %><% end %> <%= @e %>"####, r####"ArgumentError original"####),
    ("thrown", r####"<% @words.each do |x| %><% catch(:skip) do %><% throw :skip if x == "1" %><%= x %><% end %><% end %>"####, r####"ac"####),
];

pub fn app() -> emit_and_run::Overlay {
    let each = |line: fn(&str) -> String| PAGES.iter().map(|(name, ..)| line(name)).collect::<String>();
    let routes = each(|name| format!("  get \"/{name}\", to: \"shapes#{name}\"\n"));
    let actions = each(|name| format!("  def {name}\n  end\n\n"));
    let cases: String = PAGES
        .iter()
        .map(|(name, _, page)| format!("  test \"{name}\" do\n    get \"/{name}\"\n    assert_equal \"{page}\", response.body\n  end\n\n"))
        .collect();
    let app = emit_and_run::real_blog()
        .edit("config/routes.rb", "  root \"articles#index\"\n", &format!("  root \"articles#index\"\n{routes}"))
        .write(
            "app/controllers/shapes_controller.rb",
            &format!("class ShapesController < ApplicationController\n  layout false\n  before_action :set\n\n{actions}  private\n\n  def set\n    @zero = 0\n    @word = \"z\"\n    @e = \"original\"\n    @words = [\"a\", \"1\", \"c\"]\n  end\nend\n"),
        )
        .write(TEST, &format!("require \"test_helper\"\n\nclass ShapesControllerTest < ActionDispatch::IntegrationTest\n{cases}end\n"));
    PAGES.iter().fold(app, |app, (name, template, _)| app.write(&format!("app/views/shapes/{name}.html.erb"), template))
}
