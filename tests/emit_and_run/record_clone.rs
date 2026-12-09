use super::record_clone_app::{app, script};

#[test]
fn a_clone_shares_its_records_attributes() {
    app().run_ruby(&script()).assert_passes();
}

#[test]
fn a_model_never_cloned_carries_nothing() {
    let tree: std::collections::HashMap<std::path::PathBuf, Vec<u8>> = [
        ("db/schema.rb", super::record_clone_app::SCHEMA),
        ("app/models/account.rb", super::record_clone_app::ACCOUNT),
        ("app/models/note.rb", "class Note < ActiveRecord::Base\nend\n"),
        ("app/models/profile.rb", super::record_clone_app::PROFILE),
        ("app/models/tag.rb", super::record_clone_app::TAG),
    ]
    .into_iter()
    .map(|(p, c)| (std::path::PathBuf::from(p), c.as_bytes().to_vec()))
    .collect();
    let mut app = roundhouse::ingest::ingest_app_from_tree(tree).expect("ingest");
    roundhouse::session::analyze_and_lower(&mut app);
    let files = roundhouse::emit::ruby::emit_lowered_models(&app);
    let source = |stem: &str| {
        files.iter().find(|f| f.path.to_string_lossy().ends_with(stem)).map(|f| f.content.clone()).unwrap_or_default()
    };
    let account = source("models/account.rb");
    assert!(account.contains("def __share_columns") && account.contains("_token_3d("), "{account}");
    let profile = source("models/profile.rb");
    assert!(profile.contains("def note_from(&__shared_block)"), "{profile}");
    let tag = source("models/tag.rb");
    assert!(!tag.is_empty() && !tag.contains("__share_columns"), "{tag}");
    let note = source("models/note.rb");
    assert!(!note.is_empty() && !note.contains("__share_columns") && !note.contains("def clone"), "{note}");
}
