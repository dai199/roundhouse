use super::sti_belongs_to_app::{app, SCRIPT};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_subclass_belongs_to_what_it_declares_natively() {
    let run = app().run_spinel_with_db(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("merchants passed"), "{}", run.stdout);
}
