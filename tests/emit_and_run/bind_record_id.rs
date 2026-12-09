//! The Ruby lane of `support/bind_record_id_app.rs`.

use super::bind_record_id_app::{TEST, app};

#[test]
fn a_record_binds_as_its_id() {
    app().run_test(TEST).assert_passes();
}
