//! #1681: an app helper called from a template. The strict targets render
//! `app_helpers_app` in their own toolchain suites; here is what the ruby
//! target renders for it, and the calls the strict targets refuse.

use super::{app_helpers_app, emit_and_run};
use roundhouse::project::BuildTarget;

const STRICT: [BuildTarget; 5] = [BuildTarget::Rust, BuildTarget::Typescript, BuildTarget::Go, BuildTarget::Python, BuildTarget::Crystal];

#[test]
fn app_helpers_render_as_rails_does() {
    app_helpers_app::app().run_test("test/controllers/probes_controller_test.rb").assert_passes();
}

#[test]
fn app_helpers_are_view_functions_on_the_strict_targets() {
    for target in STRICT {
        let (_, errors) = app_helpers_app::app().emit(target);
        assert!(errors.is_empty(), "{target:?}: {errors:?}");
    }
}

fn index_with(helper: &str, call: &str) -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write("app/helpers/odd_helper.rb", &format!("module OddHelper\n{helper}end\n"))
        .edit("app/views/articles/index.html.erb", "<%= turbo_stream_from \"articles\" %>\n", &format!("<%= turbo_stream_from \"articles\" %>\n{call}\n"))
}

/// What a view function cannot carry is an error at the call, never a call left bare.
#[test]
fn a_helper_call_a_strict_target_cannot_carry_is_refused() {
    let badge = "  def badge(t)\n    content_tag(:b, t)\n  end\n";
    let boxed = format!("{badge}  def boxed(t)\n    content_tag(:p, t)\n  end\n");
    for (helper, call, reason) in [
        ("  def odd\n    @title.to_s\n  end\n", "<%= odd %>", "reads the view's `@title`"),
        ("  def odd(&block)\n    capture(&block)\n  end\n", "<%= odd do %>x<% end %>", "takes a block"),
        ("  LIMIT = 3\n  def odd\n    LIMIT.to_s\n  end\n", "<%= odd %>", "LIMIT`"),
        ("  def odd\n    request.path\n  end\n", "<%= odd %>", "calls `request`"),
        ("  def odd(t)\n    truncate(t, length: 5)\n  end\n", "<%= odd(\"<abcdef>\") %>", "calls `truncate`"),
        ("  def odd(t)\n    inner(t)\n  end\n  def inner(t)\n    \"#{@a}#{t}\"\n  end\n", "<%= odd(\"x\") %>", "it calls `inner`"),
        ("  def odd(a, b = Time.now.year.to_s)\n    a + b\n  end\n", "<%= odd(\"x\") %>", "omits `b`"),
        ("  def odd(a)\n    a.to_s\n  end\n", "<%= odd(1) %><%= odd(\"x\") %>", "not one type"),
        ("  def odd(a:, b:)\n    \"#{a}#{b}\"\n  end\n", "<% i = 0 %><%= odd(b: (i += 1), a: (i += 1)) %>", "another order"),
        (badge, "<% x = badge(\"a\") %><%= x %>", "kept in a local"),
        (boxed.as_str(), "<%= boxed(badge(\"a\")) %>", "passes it markup"),
        (boxed.as_str(), "<%= boxed(tag.i(\"a\")) %>", "passes it markup"),
    ] {
        for target in STRICT {
            let (_, errors) = index_with(helper, call).emit(target);
            assert!(errors.iter().any(|e| e.contains("app helper call not supported") && e.contains(reason)), "{target:?} {call}: {errors:?}");
        }
    }
}

/// Go's nil String is `""`, and a nil written at a call is no Rust `String`.
#[test]
fn a_parameter_that_may_be_nil_is_refused_on_go_and_rust() {
    let app = || index_with("  def odd(t)\n    t.nil? ? \"none\" : t\n  end\n", "<%= odd(nil) %><%= odd(\"x\") %>");
    for target in [BuildTarget::Go, BuildTarget::Rust] {
        let (_, errors) = app().emit(target);
        assert!(errors.iter().any(|e| e.contains("its `t` may be nil")), "{target:?}: {errors:?}");
    }
}

/// No app with a helper has been run on these.
#[test]
fn an_app_helper_call_is_refused_on_the_targets_not_run() {
    for target in [BuildTarget::Kotlin, BuildTarget::Swift, BuildTarget::CSharp, BuildTarget::Elixir] {
        let (_, errors) = index_with("  def odd(t)\n    t + \"!\"\n  end\n", "<%= odd(\"x\") %>").emit(target);
        assert!(errors.iter().any(|e| e.contains("app helper call not supported")), "{target:?}: {errors:?}");
    }
}

/// A class method of the helper's name keeps its html-safe mark to itself: the helper's text is still escaped.
#[test]
fn a_class_methods_mark_does_not_reach_the_helper_of_its_name() {
    let view = |own: &str| {
        let (dir, errors) = super::emit_and_run::real_blog()
            .write("app/helpers/caption_helper.rb", &format!("module CaptionHelper\n  def caption(text)\n    text\n  end\n{own}end\n"))
            .edit("app/views/articles/index.html.erb", "<%= turbo_stream_from \"articles\" %>\n", "<%= turbo_stream_from \"articles\" %>\n<%= caption(\"<b>\") %>\n")
            .emit(BuildTarget::Rust);
        assert!(errors.is_empty(), "{errors:#?}");
        let mut lines = Vec::new();
        for entry in std::fs::read_dir(dir.join("src/views")).expect("views").flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            lines.extend(text.lines().filter(|l| l.contains("caption(")).map(|l| l.trim().to_string()));
        }
        lines
    };
    let plain = view("");
    assert!(!plain.is_empty());
    assert_eq!(view("\n  def self.caption(text)\n    text.html_safe\n  end\n"), plain);
}

/// A branch that runs something before its literal still answers a `String` in the `Some`.
#[test]
fn a_literal_at_the_end_of_a_branch_is_owned_on_rust() {
    let (dir, errors) = emit_and_run::real_blog()
        .write("app/helpers/note_helper.rb", "module NoteHelper\n  def noted(flag)\n    if flag\n      logged = 1\n      \"x\"\n    end\n  end\nend\n")
        .edit("app/views/articles/index.html.erb", "<%= turbo_stream_from \"articles\" %>\n", "<%= turbo_stream_from \"articles\" %>\n<%= noted(true) %>\n")
        .emit(BuildTarget::Rust);
    assert!(errors.is_empty(), "{errors:#?}");
    let helper = std::fs::read_to_string(dir.join("src/views/note_helper.rs")).expect("note_helper.rs");
    assert!(helper.contains("\"x\" }.to_string())"), "{helper}");
}
