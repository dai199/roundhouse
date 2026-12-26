//! #1676: a template's `request`. The ruby family reads
//! `ActionController::Current.request`; no other target gives its views one.

use super::emit_and_run;
use roundhouse::project::BuildTarget;

fn index_with(markup: &str) -> emit_and_run::Overlay {
    emit_and_run::real_blog().edit(
        "app/views/articles/index.html.erb",
        "<%= turbo_stream_from \"articles\" %>\n",
        &format!("<%= turbo_stream_from \"articles\" %>\n{markup}\n"),
    )
}

const TARGETS: [BuildTarget; 9] = [
    BuildTarget::Rust,
    BuildTarget::Typescript,
    BuildTarget::Go,
    BuildTarget::Python,
    BuildTarget::Crystal,
    BuildTarget::Kotlin,
    BuildTarget::Swift,
    BuildTarget::CSharp,
    BuildTarget::Elixir,
];

#[test]
fn a_views_request_renders_on_the_ruby_target() {
    index_with("<p id=\"path\"><%= request.path %></p><p id=\"nav\"><%= request.path == articles_path %></p>")
        .write(
            "test/controllers/view_request_controller_test.rb",
            "require \"test_helper\"\n\nclass ViewRequestControllerTest < ActionDispatch::IntegrationTest\n  test \"the page reads its request\" do\n    get articles_url\n    assert_select \"p#path\", \"/articles\"\n    assert_select \"p#nav\", \"true\"\n  end\nend\n",
        )
        .run_test("test/controllers/view_request_controller_test.rb")
        .assert_passes();
}

#[test]
fn a_views_request_is_refused_off_the_ruby_family() {
    for target in TARGETS {
        let (_, errors) = index_with("<%= request.path %><%= link_to \"a\", request.path %>").emit(target);
        let found = errors.iter().filter(|e| e.contains("request in a view not supported")).count();
        assert_eq!(found, 2, "{target:?}: {errors:?}");
    }
}

/// A partial's own local is not the request.
#[test]
fn a_partials_local_named_request_is_not_refused() {
    for target in TARGETS {
        let (_, errors) = index_with("<%= render \"asked\", request: \"x\" %>")
            .write("app/views/articles/_asked.html.erb", "<p><%= request %></p>\n")
            .emit(target);
        assert!(!errors.iter().any(|e| e.contains("request in a view")), "{target:?}: {errors:?}");
    }
}

/// Nor is one the action gives its template.
#[test]
fn a_templates_local_named_request_is_not_refused() {
    let (_, errors) = emit_and_run::real_blog()
        .write("app/views/articles/asked.html.erb", "<p><%= request %></p>\n")
        .edit("app/controllers/articles_controller.rb", "  def new\n", "  def asked\n    render :asked, locals: { request: \"x\" }\n  end\n\n  def new\n")
        .edit("config/routes.rb", "  resources :articles do\n", "  get \"/asked\", to: \"articles#asked\"\n  resources :articles do\n")
        .emit(BuildTarget::Rust);
    assert!(!errors.iter().any(|e| e.contains("request in a view")), "{errors:?}");
}

/// A partial's own name is a local only where a render gives it an object.
#[test]
fn a_partial_named_request_reads_the_request() {
    let (_, errors) = index_with("<%= render \"articles/request\" %>")
        .write("app/views/articles/_request.html.erb", "<p><%= request.path %></p>\n")
        .emit(BuildTarget::Rust);
    assert!(errors.iter().any(|e| e.contains("request in a view")), "{errors:?}");
}
