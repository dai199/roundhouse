use super::jwt_gem::{ASSERTIONS, V2, V3, answers, app, expected};

fn compare(version: &str) {
    let run = app(version).run_spinel(ASSERTIONS);
    run.assert_passes();
    assert_eq!(answers(&run.stdout), expected(version), "jwt {version}");
}

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn jwt_2_answers_as_the_gem_does_natively() {
    compare(V2);
}

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn jwt_3_answers_as_the_gem_does_natively() {
    compare(V3);
}
