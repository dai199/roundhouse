# actionpack 8.1.4: what tests/route_helper_nil_segment.rs checks.
#
#     ruby tests/route_helper_nil_segment/oracle.rb
require "action_controller"
routes = ActionDispatch::Routing::RouteSet.new
routes.draw do
  get "/zones/:zone_id/items/:id", to: "comments#show", as: :zone_item
  get "/tree/*path", to: "articles#index", as: :tree
  get "/number/:id", to: "articles#index", as: :number, constraints: { id: /\d+/ }
  get "/team/:team(/:tab)", to: "articles#index", as: :team
  resources :articles do
    resources :comments, only: [:create, :destroy]
  end
end
RouteHelpers = Class.new { include routes.url_helpers }.new
# The app's own class and expectations, from the test: only where it finds the helpers differs.
source = File.read(File.join(__dir__, "../route_helper_nil_segment.rs"))
Rails = Struct.new(:application).new(Struct.new(:routes).new(routes)) unless defined?(Rails)
eval source[/const ROUTE_PROBE: &str = r##"(.*?)"##;/m, 1]
eval source[/^WANT = \[.*?^\]$/m]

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
eval source[/const EXPLICIT_NIL: &str = r##"(.*?)"##;/m, 1]
puts "nil segment passed"
