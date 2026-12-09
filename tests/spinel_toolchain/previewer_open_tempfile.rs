//! The native half of `emit_and_run::previewer_open_tempfile`.

use super::previewer_open_tempfile_app::{app, SCRIPT};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_previewer_subclass_writes_through_open_tempfile_natively() {
    let run = app().run_spinel(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("previewer open_tempfile passed"), "{}", run.stdout);
}
