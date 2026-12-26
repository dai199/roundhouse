use super::forbid_raw_params_app::{TEST, app};

#[test]
fn a_model_refuses_params_no_permit_answered() {
    app().run_test(TEST).assert_passes();
}

#[test]
fn an_app_that_permits_all_parameters_hands_them_over() {
    app()
        .edit(
            "config/application.rb",
            "    config.load_defaults 8.1\n",
            "    config.load_defaults 8.1\n    config.action_controller.permit_all_parameters = true\n",
        )
        .write(
            TEST,
            "require \"test_helper\"\n\nclass TagsControllerTest < ActionDispatch::IntegrationTest\n  test \"all\" do\n    get \"/new_raw\", params: { tag: { name: \"a\", secret: \"s\" } }\n    assert_equal \"a-s\", response.body\n  end\nend\n",
        )
        .run_test(TEST)
        .assert_passes();
}
