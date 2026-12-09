//! activerecord-typedstore 1.6's `typed_store :col do |s| … end`, read and written as the gem does: a created record
//! stores every declared default but a nil one, a write casts through the declared type and stores the YAML the gem
//! dumps, and a NULL column reads the defaults and saves them. The expected values are the gem's, from Rails 8.1.4.

use super::typed_store_rails_contract::{SCRIPT, WANT, app};

#[test]
fn a_typed_store_reads_and_writes_as_the_gem_does() {
    app().run_ruby(&format!("{SCRIPT}raise \"got: #{{got.inspect}}\" unless got.inspect == {WANT:?}\nputs \"typed_store passed\"\n")).assert_passes();
}


/// An attribute with no default reads nil until written, so its Spinel signature says so: typed `Integer`, a
/// nil read became 0 in a larger program (lobsters' avatar select then selected its `0` option). A Boolean's reader
/// makes nil false, and an attribute with a default never reads nil.
#[test]
fn a_typed_store_attribute_with_no_default_is_nilable_on_spinel() {
    let (emitted, errors) = app().emit(roundhouse::project::BuildTarget::Spinel);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let rbs = std::fs::read_to_string(emitted.join("app/models/user.rbs")).unwrap();
    for want in [
        "def avatar_source: () -> Integer?",
        "def totp_secret: () -> String?",
        "def prefers_color_scheme: () -> String\n",
        "def email_notifications: () -> bool",
    ] {
        assert!(rbs.contains(want), "missing `{want}`:\n{rbs}");
    }
}
