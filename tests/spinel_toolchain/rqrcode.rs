use super::rqrcode_gem::{ASSERTIONS, answers, app, expected};

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn rqrcode_answers_as_the_gem_does_natively() {
    let Some(app) = app() else { return };
    let run = app.run_spinel(ASSERTIONS);
    run.assert_passes();
    assert_eq!(answers(&run.stdout), expected());
}
