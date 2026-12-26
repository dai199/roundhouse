//! The native half of `emit_and_run::date_input`.

use super::date_input_app::{TEST, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_date_column_reads_what_a_form_holds_natively() {
    app().run_spin_test(TEST).assert_passes();
}
