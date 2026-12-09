//! The Ruby lane of `support/new_record_nil_id_app.rs`.

use super::new_record_nil_id_app::{SCRIPT, app};

#[test]
fn a_new_record_has_a_nil_id_until_saved() {
    app().run_ruby(SCRIPT).assert_passes();
}
