//! A view's bare `_url` takes the request's host, as Rails' `url_options` does, even when the app defines
//! `Rails.application.domain` itself (lobsters' canonical `lobste.rs`): Rails' `url_for` never reads that method.
//! Over HTTP because the test harness pins the integration session's origin instead.

use super::{emit_and_run, native_http};

fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "config/application.rb",
            "    # config.eager_load_paths << Rails.root.join(\"extras\")\n  end\nend\n",
            "    # config.eager_load_paths << Rails.root.join(\"extras\")\n  end\nend\n\nclass << Rails.application\n  def domain\n    \"canonical.example\"\n  end\nend\n",
        )
        .edit(
            "app/views/articles/index.html.erb",
            "<%= turbo_stream_from \"articles\" %>\n",
            "<%= turbo_stream_from \"articles\" %>\n<p id=\"absolute\"><%= articles_url %></p>\n",
        )
}

#[test]
#[ignore = "requires Spinel; run in its CI lane"]
fn a_view_url_takes_the_request_host_over_an_app_domain() {
    let tree = app().native_http_tree();
    let server = native_http::Server::start(&tree);
    let index = server.get("/articles");
    assert_eq!(index.status, 200, "index:\n{}", server.log());
    assert!(
        index.body.contains("<p id=\"absolute\">http://127.0.0.1/articles</p>"),
        "absolute url:\n{}",
        index.body.lines().find(|l| l.contains("id=\"absolute\"")).unwrap_or("<missing>")
    );
}
