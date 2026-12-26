//! The Spinel emit of `support/gem_binding_app.rs` (#2916). The Ruby family keeps the call: CRuby answers it.

use roundhouse::build_target::BuildTarget;
use roundhouse::diagnostic::{DiagnosticKind, Severity};

use super::gem_binding_app as contract;

fn reported(app: super::emit_and_run::Overlay, target: BuildTarget) -> Vec<(Severity, String)> {
    app.emit_warnings(target)
        .into_iter()
        .filter(|d| matches!(&d.kind, DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "binding"))
        .map(|d| (d.severity, d.message))
        .collect()
}

#[test]
fn the_spinel_emit_reports_a_gems_binding_and_raises_where_it_would_be_made() {
    let (dir, errors) = contract::app().emit(BuildTarget::Spinel);
    assert!(errors.is_empty(), "{errors:#?}");
    let gizmo = std::fs::read_to_string(dir.join("app/models/gizmo.rb")).expect("gizmo.rb");
    assert!(gizmo.contains(&format!("raise NotImplementedError.new(\"{}\")", contract::MESSAGE)), "{gizmo}");
    assert!(!gizmo.contains("{ binding }"), "{gizmo}");
    let report = std::fs::read_to_string(dir.join("app/models/widget_report.rb")).expect("widget_report.rb");
    assert!(report.contains("binding.local_variable_get(:count)"), "{report}");
    let found = reported(contract::app(), BuildTarget::Spinel);
    assert!(matches!(found.as_slice(), [(Severity::Warning, m)] if m.contains("raises NotImplementedError")), "{found:?}");
}

#[test]
fn the_ruby_emit_keeps_the_binding() {
    assert!(reported(contract::app(), BuildTarget::Ruby).is_empty());
    let run = contract::app().run_ruby("raise unless WidgetReport.local(count: 3) == 3\nraise unless WidgetReport.load(\"1\").is_a?(Integer)\n");
    run.assert_passes();
}

/// A `raise` where the program loads would stop every run of a tree that built, so that call stays, as an error.
#[test]
fn a_binding_made_while_the_program_loads_is_an_error() {
    let app = || contract::app().write("app/models/widget_report.rb", "module WidgetReport\n  NOW = [1].map { |x| binding.local_variables.size + x }\n  LATE = lambda { binding }\nend\n");
    let (_, errors) = app().emit(BuildTarget::Spinel);
    assert!(errors.len() == 1 && errors[0].contains("runs as the program loads"), "{errors:#?}");
    assert!(app().emit(BuildTarget::Ruby).1.is_empty());
}

/// An app method named `binding` answers the call instead of `Kernel`'s.
#[test]
fn an_apps_own_binding_method_is_left_alone() {
    let (dir, errors) = contract::app()
        .write("app/models/widget_report.rb", "class WidgetReport\n  def binding = \"hardcover\"\n  def line = \"in #{binding}\"\nend\n")
        .emit(BuildTarget::Spinel);
    assert!(errors.is_empty(), "{errors:#?}");
    let report = std::fs::read_to_string(dir.join("app/models/widget_report.rb")).expect("widget_report.rb");
    assert!(report.contains("#{binding}"), "{report}");
}

/// An initializer runs as the program loads, too.
#[test]
fn a_binding_an_initializer_makes_is_an_error() {
    let (_, errors) = contract::app().write("config/initializers/names.rb", "NAMES = binding.local_variables.size\nputs binding.local_variables.size\n").emit(BuildTarget::Spinel);
    assert!(!errors.is_empty() && errors.iter().all(|e| e.contains("runs as the program loads")), "{errors:#?}");
}
