//! #991, native, over `support/response_values_app.rs`.

use super::response_values_app::{app, ANSWERS};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_response_call_answers_as_rails_does_natively() {
    app()
        .run_spinel_with_db(&format!(
            r##"{ANSWERS}.each do |action, stop, status, text, value|
  controller = NotesController.new
  controller.params = {{ "stop" => stop }}
  controller.process_action(action)
  read = controller.headers["X-Value"]
  raise "#{{action}} #{{stop}}: #{{controller.status}} #{{controller.__rh_response_body}} #{{read.inspect}}" unless controller.status == status && (text.nil? || controller.__rh_response_body == text) && read == value
end
"##
        ))
        .assert_passes();
}
