use super::belongs_to_default_app::{app, OFF, SCRIPT};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_parent_is_optional_where_the_app_says_so_natively() {
    let run = app(OFF).run_spinel_with_db(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("parents passed"), "{}", run.stdout);
}
