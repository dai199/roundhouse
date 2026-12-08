//! `Klass.new(…, k: v)` and `Klass.new(x, **options)` on a class that
//! `extend Forwardable` (or `SingleForwardable`). Neither module defines
//! `new`, `allocate` or an `extended` hook (Ruby 4.0.7: its instance
//! methods are the `def_delegator` family, `extended` is `Module`'s), so
//! the class's `new` is still `Class#new` and its keywords bind as the
//! source's. Before, any `extend` of a module the app does not define
//! made the constructor lookup unmodeled and every keyword call to the
//! class a raise.

#[path = "support/scratch.rs"]
mod scratch;
#[path = "support/emit_and_run.rs"]
#[allow(dead_code)]
mod emit_and_run;

use roundhouse::project::BuildTarget;

const REFUSAL: &str = "unmodeled constructor lookup";

include!("constructor_extend_forwardable/shared.rs");

#[test]
fn a_class_extending_forwardable_keeps_its_keyword_constructor_calls() {
    for extend in ["extend Forwardable", "extend SingleForwardable"] {
        for target in [BuildTarget::Ruby, BuildTarget::Spinel] {
            let (_emitted, errors) = app(extend).emit(target);
            assert!(!errors.iter().any(|e| e.contains("constructor keyword arguments")), "{extend} {target:?}: {errors:#?}");
        }
    }
}

#[test]
fn a_class_extending_forwardable_binds_keywords_as_ruby_does() {
    let run = app("extend Forwardable").run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("forwardable constructor passed"), "{}", run.stdout);
}

/// An `extend` of a module nothing has verified still refuses.
#[test]
fn an_extend_of_an_unknown_module_is_still_refused() {
    let (_emitted, errors) = app("extend Gem::Deprecate").emit(BuildTarget::Ruby);
    assert!(errors.iter().any(|e| e.contains(REFUSAL)), "not refused: {errors:#?}");
}
