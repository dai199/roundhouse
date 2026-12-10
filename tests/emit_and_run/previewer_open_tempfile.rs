//! Rails' `ActiveStorage::Previewer#open_tempfile` yields a temp file and removes it after the block, privately.

use super::previewer_open_tempfile_app::{app, SCRIPT};
use roundhouse::project::BuildTarget;

#[test]
fn a_previewer_subclass_writes_through_open_tempfile() {
    let (_, errors) = app().emit(BuildTarget::Ruby);
    assert!(errors.is_empty(), "{errors:#?}");
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("previewer open_tempfile passed"), "{}", run.stdout);
}
