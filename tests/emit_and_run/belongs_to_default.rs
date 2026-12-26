use super::belongs_to_default_app::{app, OFF, SCRIPT};

#[test]
fn a_parent_is_optional_where_the_app_says_so() {
    let run = app(OFF).run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("parents passed"), "{}", run.stdout);
}

/// What a book without parents lacks, under each setting.
#[test]
fn the_defaults_version_decides_when_the_app_says_nothing() {
    let all = r#"["Shelf must exist", "Author must exist", "Editor must exist", "Printer must exist"]"#;
    let some = r#"["Editor must exist", "Printer must exist"]"#;
    for (settings, want) in [
        ("    config.load_defaults 8.1\n", all),
        ("    config.load_defaults Rails::VERSION::STRING.to_f\n", all),
        ("    config.load_defaults 4.2\n", some),
        ("", some),
    ] {
        let script = format!("got = Book.missing(title: \"t\")\nraise got.inspect unless got == {want}\n");
        app(settings).run_ruby(&script).assert_passes();
    }
}
