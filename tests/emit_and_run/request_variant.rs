//! The templates of `request_variant_app`.

use super::request_variant_app;

#[test]
fn a_request_variant_picks_the_template() {
    request_variant_app::app().run_test(request_variant_app::TEST).assert_passes();
}

/// Only the Ruby family's request has a variant.
#[test]
fn a_strict_target_reports_the_variant() {
    let (_emitted, errors) = request_variant_app::app().emit(roundhouse::project::BuildTarget::Rust);
    assert!(errors.iter().any(|e| e.contains("request variant template")), "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("ActionDispatch::Request reader")), "{errors:?}");
}

#[test]
fn an_arm_per_variant_is_reported() {
    let (_emitted, errors) = request_variant_app::app()
        .edit(
            "app/controllers/portals_controller.rb",
            "    @who = \"ann\"\n",
            "    @who = \"ann\"\n    respond_to do |format|\n      format.html do |html|\n        html.plain { head :ok }\n      end\n      format.json { head :ok }\n    end\n",
        )
        .emit(roundhouse::project::BuildTarget::Ruby);
    assert!(errors.iter().any(|e| e.contains("per request variant")), "{errors:?}");
}

#[test]
fn a_variant_without_the_plain_template_is_reported() {
    let errors =
        request_variant_app::app().write("app/views/portals/only.html+plain.erb", "<p>only</p>").check_errors();
    assert!(errors.iter().any(|e| e.contains("`portals/only` has templates for request variants")), "{errors:?}");
}
