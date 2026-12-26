use super::untyped_return_app::{PREFS_SCRIPT, app};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_return_with_an_untyped_path_keeps_its_value_natively() {
    let run = app().run_spinel(PREFS_SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("untyped returns passed"), "{}", run.stdout);
}
