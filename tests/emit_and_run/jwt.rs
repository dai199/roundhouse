//! jwt: the gem itself on the ruby family, compiled from its source on Spinel.

use roundhouse::build_target::BuildTarget;

use super::jwt_gem::{ASSERTIONS, V2, V3, answers, app, app_with, expected};

#[test]
fn the_ruby_tree_runs_the_version_the_app_locks() {
    for version in [V2, V3] {
        let run = app(version).run_ruby(ASSERTIONS);
        run.assert_passes();
        assert_eq!(answers(&run.stdout), expected(version), "jwt {version}");
    }
}

#[test]
fn the_spinel_tree_compiles_either_version_in() {
    for version in [V2, V3] {
        let (tree, errors) = app(version).emit(BuildTarget::Spinel);
        assert!(errors.is_empty(), "jwt {version}: {errors:#?}");
        let decode = std::fs::read_to_string(tree.join("app/models/jwt/decode.rb")).expect("the compiled gem");
        assert!(decode.contains("def decode_segments"), "{decode}");
    }
}

/// Spinel has no certificate store that verifies a chain, so an app that hands jwt an `x5c` is told so.
#[test]
fn a_certificate_chain_stays_unsupported_on_spinel() {
    let reader = "class CertToken\n  def self.read(token, roots)\n    JWT.decode(token, nil, true, algorithms: [\"RS256\"], x5c: { root_certificates: roots })\n  end\nend\n";
    let (_, errors) = app_with(V3, "app/models/cert_token.rb", reader).emit(BuildTarget::Spinel);
    assert!(!errors.is_empty(), "x5c emitted clean");
}
