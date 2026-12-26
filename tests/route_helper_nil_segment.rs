//! A path helper given a nil or empty required segment raises
//! `ActionController::UrlGenerationError` with Rails' message, as
//! actionpack 8.1.4 does, instead of building "/articles//comments"
//! (roundhouse#1475). Its oracle, on the same calls:
//!
//!     ruby tests/route_helper_nil_segment/oracle.rb
//!
//! With an option beside the segments Rails words it "possible unmatched
//! constraints", shows each value as given, and builds the path for an
//! empty segment (roundhouse#1498). The app makes those calls itself
//! (`RouteProbe`), since a call's options are what its helper takes; the
//! oracle makes the same ones.

#[path = "support/emit_and_run.rs"]
#[allow(dead_code)]
mod emit_and_run;

/// What the oracle checks `CALLS` answer.
const SCRIPT: &str = r##"
WANT = [
  'No route matches {action: "show", controller: "comments", id: 5, page: 2, zone_id: nil}, possible unmatched constraints: [:zone_id]',
  'No route matches {action: "show", controller: "comments", id: nil, sort: "a", zone_id: nil}, possible unmatched constraints: [:id, :zone_id]',
  'No route matches {action: "show", controller: "comments", format: :json, id: 5, page: 3, zone_id: nil}, possible unmatched constraints: [:zone_id]',
  'No route matches {action: "show", controller: "comments", id: 5, zone_id: nil}, possible unmatched constraints: [:zone_id]',
  'No route matches {action: "create", article_id: nil, controller: "comments", format: :json}, possible unmatched constraints: [:article_id]',
  'No route matches {action: "index", controller: "articles", page: 4, path: ""}, possible unmatched constraints: [:path]',
  'No route matches {action: "index", controller: "articles", id: ""}, possible unmatched constraints: [:id]',
  'No route matches {action: "index", controller: "articles", tab: "t", team: nil}, possible unmatched constraints: [:team]',
  'No route matches {action: "index", controller: "articles", team: nil}, missing required keys: [:team]',
  "/zones//items/5?page=6",
  "/articles//comments.json",
]
def check(label, got, want)
  raise "#{label}: #{got.inspect} (want #{want.inspect})" unless got == want
end
def error_of
  yield
  "no error"
rescue ActionController::UrlGenerationError => e
  e.message
end
check("a nil segment", error_of { RouteHelpers.article_comments_path(nil) },
  'No route matches {action: "create", article_id: nil, controller: "comments"}, missing required keys: [:article_id]')
check("an empty segment", error_of { RouteHelpers.article_comments_path("") },
  'No route matches {action: "create", article_id: "", controller: "comments"}, missing required keys: [:article_id]')
check("one of two segments", error_of { RouteHelpers.article_comment_path(nil, 5) },
  'No route matches {action: "destroy", article_id: nil, controller: "comments", id: "5"}, missing required keys: [:article_id]')
check("both segments", error_of { RouteHelpers.article_comment_path(nil, nil) },
  'No route matches {action: "destroy", article_id: nil, controller: "comments", id: nil}, missing required keys: [:article_id, :id]')
check("missing keys, sorted", error_of { RouteHelpers.zone_item_path(nil, nil) },
  'No route matches {action: "show", controller: "comments", id: nil, zone_id: nil}, missing required keys: [:id, :zone_id]')
RouteProbe.lines.each_with_index { |line, i| check("option call #{i}", line, WANT[i]) }
check("every option call", RouteProbe.lines.length, WANT.length)
check("a filled segment", RouteHelpers.article_comments_path(1), "/articles/1/comments")
puts "nil segment passed"
"##;

/// Not in `SCRIPT`: the Spinel tree's helper cannot tell an explicit nil option from an omitted one.
const EXPLICIT_NIL: &str = r##"
check("an explicit nil option", RouteProbe.new.explicit_nil,
  'No route matches {action: "show", controller: "comments", id: 5, page: nil, zone_id: nil}, possible unmatched constraints: [:zone_id]')
"##;

const ROUTE_PROBE: &str = r##"class RouteProbe
  include Rails.application.routes.url_helpers

  def self.lines
    new.lines
  end

  def answer
    yield
  rescue ActionController::UrlGenerationError => e
    e.message
  end

  def explicit_nil
    none = nil
    answer { zone_item_path(none, 5, page: nil) }
  end

  def lines
    none = nil
    empty = ""
    [
      answer { zone_item_path(none, 5, page: 2) },
      answer { zone_item_path(none, none, sort: "a") },
      answer { zone_item_path(none, 5, format: :json, page: 3) },
      answer { zone_item_path(none, 5, anchor: "a") },
      answer { article_comments_path(none, format: :json) },
      answer { tree_path(empty, page: 4) },
      answer { number_path(empty) },
      answer { team_path(none, "t") },
      answer { team_path(none) },
      answer { zone_item_path(empty, 5, page: 6) },
      answer { article_comments_path(empty, format: :json) },
    ]
  end
end
"##;

/// real-blog, plus a route whose segments aren't in sorted order and a
/// view call that generates the `.json` variant of `article_comments_path`.
fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  get \"/zones/:zone_id/items/:id\", to: \"comments#show\", as: :zone_item\n  get \"/tree/*path\", to: \"articles#index\", as: :tree\n  get \"/number/:id\", to: \"articles#index\", as: :number, constraints: { id: /\\d+/ }\n  get \"/team/:team(/:tab)\", to: \"articles#index\", as: :team\n",
        )
        .write("app/models/route_probe.rb", ROUTE_PROBE)
        .edit(
            "app/views/articles/show.html.erb",
            "py-2 rounded\" %>\n<% end %>\n",
            "py-2 rounded\" %>\n<% end %>\n<%= link_to \"JSON\", article_comments_path(@article, format: :json) %>\n",
        )
}

#[test]
fn a_nil_required_segment_raises_on_ruby() {
    let run = app().run_ruby(&format!("{SCRIPT}{EXPLICIT_NIL}"));
    run.assert_passes();
    assert!(run.stdout.contains("nil segment passed"), "{}", run.stdout);
}

#[test]
#[ignore = "requires the Spinel toolchain"]
fn a_nil_required_segment_raises_on_spinel() {
    let run = app().run_spinel_with_db(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("nil segment passed"), "{}", run.stdout);
}

/// A `direct` helper named like a demanded format variant
/// (`article_path(@article, format: :featured)` demands
/// `article_featured_path`) is the app's own: Ruby calls its definition,
/// which comes last, and it gets no route-segment guard (review, mod.rs:468).
#[test]
fn a_direct_helper_named_like_a_format_variant_is_not_guarded() {
    let run = app()
        .edit(
            "config/routes.rb",
            "  root \"articles#index\"\n",
            "  root \"articles#index\"\n  direct :article_featured do |article, options|\n    article.nil? ? \"/featured\" : \"/featured/#{article.id}\"\n  end\n",
        )
        .edit(
            "app/views/articles/show.html.erb",
            "<%= link_to \"JSON\", article_comments_path(@article, format: :json) %>\n",
            "<%= link_to \"JSON\", article_comments_path(@article, format: :json) %>\n<%= link_to \"Featured\", article_path(@article, format: :featured) %>\n",
        )
        .run_ruby("raise RouteHelpers.article_featured_path(nil).inspect unless RouteHelpers.article_featured_path(nil) == \"/featured\"\nputs \"direct helper passed\"\n");
    run.assert_passes();
    assert!(run.stdout.contains("direct helper passed"), "{}", run.stdout);
}
