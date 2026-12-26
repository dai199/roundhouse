//! `add_flash_types :error` (roundhouse#1209): the options of `redirect_to` it adds, the readers of the controller and
//! its views, and the forms the compiler refuses.

use super::emit_and_run::{self, Overlay};
use super::flash_types_app;

#[test]
fn a_declared_flash_type_is_what_rails_makes_of_it() {
    flash_types_app::app().run_test(flash_types_app::TEST_PATH).assert_passes();
}

fn articles_with(line: &str) -> Overlay {
    emit_and_run::real_blog().edit(
        "app/controllers/articles_controller.rb",
        "class ArticlesController < ApplicationController\n",
        &format!("class ArticlesController < ApplicationController\n{line}\n"),
    )
}

#[test]
fn a_type_the_compiler_cannot_name_is_reported() {
    for line in ["  add_flash_types(*TYPES)", "  add_flash_types \"error\""] {
        let errors = articles_with(line).check_errors();
        assert!(errors.iter().any(|e| e.contains("a flash type that is not a literal Symbol")), "{line}: {errors:?}");
    }
}

/// Rails asks the class of the running controller, so an inherited action sets the flash or not by who runs it.
#[test]
fn an_option_only_a_subclass_declares_is_reported() {
    let errors = articles_with("  def leave\n    redirect_to \"/\", error: \"x\"\n  end")
        .write("app/controllers/drafts_controller.rb", "class DraftsController < ArticlesController\n  add_flash_types :error\nend\n")
        .check_errors();
    assert!(errors.iter().any(|e| e.contains("only a subclass of this controller declares")), "{errors:?}");
}

#[test]
fn an_option_that_would_run_out_of_order_is_reported() {
    let errors = articles_with(
        "  add_flash_types :error, :warning\n  def leave\n    redirect_to \"/\", error: \"x\", notice: params[:n], warning: \"y\"\n  end",
    )
    .check_errors();
    assert!(errors.iter().any(|e| e.contains("among options whose values run code")), "{errors:?}");
    let errors = articles_with(
        "  add_flash_types :error\n  rescue_from(ArgumentError) { redirect_to \"/\", flash: params[:f], error: params[:n] }",
    )
    .check_errors();
    assert!(errors.iter().any(|e| e.contains("among options whose values run code")), "{errors:?}");
}

#[test]
fn a_target_without_an_open_flash_refuses_the_macro() {
    let (_emitted, errors) = articles_with("  add_flash_types :error").emit(roundhouse::project::BuildTarget::Rust);
    assert!(errors.iter().any(|e| e.contains("add_flash_types")), "{errors:?}");
}

/// A concern's own concern declares for the controller too, and a value Rails ignores is still run.
#[test]
fn a_nested_concern_declares_a_type_and_an_ignored_option_runs() {
    articles_with("  include Noisy\n  def leave\n    redirect_to \"/\", error: \"gone\"\n  end\n  def back\n    redirect_back_or_to \"/\", unused: mark\n  end\n  def mark\n    $marked = \"ran\"\n  end\n")
        .write("app/controllers/concerns/loud.rb", "module Loud\n  extend ActiveSupport::Concern\n  included do\n    add_flash_types :error\n  end\nend\n")
        .write("app/controllers/concerns/noisy.rb", "module Noisy\n  extend ActiveSupport::Concern\n  include Loud\nend\n")
        .edit("config/routes.rb", "  resources :articles do\n", "  get \"/leave\", to: \"articles#leave\"\n  get \"/back\", to: \"articles#back\"\n  resources :articles do\n")
        .write(
            "test/controllers/articles_controller_test.rb",
            "require \"test_helper\"\n\nclass ArticlesControllerTest < ActionDispatch::IntegrationTest\n  test \"leave\" do\n    get \"/leave\"\n    assert_equal \"gone\", flash[:error]\n    get \"/back\"\n    assert_response :redirect\n    assert_equal \"ran\", $marked\n  end\nend\n",
        )
        .run_test("test/controllers/articles_controller_test.rb")
        .assert_passes();
}

/// `replace` may set the variable the first option read.
#[test]
fn a_variable_read_before_code_that_may_set_it_is_reported() {
    let errors = articles_with("  add_flash_types :error\n  def leave\n    redirect_to \"/\", flash: @extra, error: replace\n  end\n  def replace\n    @extra = {}\n    \"x\"\n  end").check_errors();
    assert!(errors.iter().any(|e| e.contains("among options whose values run code")), "{errors:?}");
}
