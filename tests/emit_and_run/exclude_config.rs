//! `exclude:` in roundhouse.yml (#2637): the files a pattern covers are not read, and the use of a constant one of
//! them defines says so.

use super::emit_and_run::{self, Overlay};

const CONFIG: &str = "exclude:\n  - lib/rubocop/**\n  - \"{lib,app/services}/dev\"\n  - app/models/*_draft.rb\n";

/// Each excluded file has something Roundhouse refuses, or a class whose base no gem of the app has.
fn app() -> Overlay {
    emit_and_run::real_blog()
        .write("roundhouse.yml", CONFIG)
        .write("lib/rubocop/cop/custom.rb", "module Custom\n  class Cop < RuboCop::Cop::Base\n    LIMIT = 3\n    extend AutoCorrector\n  end\nend\n")
        .write("lib/dev/dev_tools.rb", "module DevTools\n  def dev\n    binding.irb\n  end\nend\n")
        .write("app/services/dev/dev_base.rb", "class DevBase < Thor\n  desc \"x\", \"y\"\nend\n")
        .write("app/models/article_draft.rb", "class ArticleDraft < NoSuchBase\nend\n")
        .write("app/models/custom/widget.rb", "module Custom\n  class Widget\n    def self.answer\n      7\n    end\n  end\nend\n")
        .write("lib/kept.rb", "class Kept\n  def self.answer\n    8\n  end\nend\n")
}

#[test]
fn excluded_files_are_not_part_of_the_app() {
    app()
        .run_ruby(
            "got = [Custom::Widget.answer, Kept.answer, defined?(Custom::Cop), defined?(DevTools), defined?(DevBase), defined?(ArticleDraft)]\nraise got.inspect unless got == [7, 8, nil, nil, nil, nil]\n",
        )
        .assert_passes();
}

/// A constant is named as Ruby resolves it, in a method, as a superclass and as a mixin.
#[test]
fn the_use_of_an_excluded_constant_names_the_pattern() {
    let messages = app().write(
        "app/models/custom/user.rb",
        "module Custom\n  class User < ::DevBase\n    include DevTools\n\n    def self.limit\n      Cop::LIMIT\n    end\n\n    def self.draft\n      ArticleDraft\n    end\n\n    def self.other\n      Unknown\n    end\n  end\nend\n",
    )
    .check_errors();
    for (file, pattern) in [
        ("app/services/dev/dev_base.rb", "{lib,app/services}/dev"),
        ("lib/dev/dev_tools.rb", "{lib,app/services}/dev"),
        ("lib/rubocop/cop/custom.rb", "lib/rubocop/**"),
        ("app/models/article_draft.rb", "app/models/*_draft.rb"),
    ] {
        let reason = format!("defined in {file}, which `exclude: {pattern}` in roundhouse.yml leaves out");
        assert_eq!(messages.iter().filter(|m| m.contains(&reason)).count(), 1, "{file}: {messages:#?}");
    }
    let unknown: Vec<&String> = messages.iter().filter(|m| m.contains("Unknown")).collect();
    assert_eq!(unknown.len(), 1, "{messages:#?}");
    assert!(!unknown[0].contains("exclude"), "{messages:#?}");
}

/// A namesake the app keeps is the one Ruby finds.
#[test]
fn a_constant_the_app_still_defines_is_not_explained_by_an_excluded_file() {
    let messages = app()
            .write("app/models/custom/cop.rb", "module Custom\n  class Cop\n    LIMIT = 4\n  end\nend\n")
            .write("app/models/custom/user.rb", "module Custom\n  class User < Cop\n    def self.limit\n      Cop::LIMIT\n    end\n  end\nend\n")
            .check_errors();
    assert!(messages.is_empty(), "{messages:#?}");
}

#[test]
fn an_exclude_entry_outside_the_app_is_refused() {
    for entry in ["../other/**", "/etc/*.rb", "\"\"", "\"lib/{a,../b}.rb\""] {
        let result = std::panic::catch_unwind(|| emit_and_run::real_blog().write("roundhouse.yml", &format!("exclude:\n  - {entry}\n")).check_errors());
        let message = result.err().and_then(|e| e.downcast_ref::<String>().cloned()).unwrap_or_default();
        assert!(message.contains("exclude entries must be"), "{entry}: {message}");
    }
}

/// Neither an ancestor's constant of the name nor a class Ruby never opens is a use of the excluded one.
#[test]
fn a_name_that_is_not_the_excluded_constant_is_not_reported() {
    let errors = emit_and_run::real_blog()
        .write("roundhouse.yml", "exclude:\n  - lib/dev\n")
        .write("lib/dev/feature.rb", "module Feature\nend\n")
        .write("app/models/base_part.rb", "class BasePart\n  module Feature\n    def feature = \"base\"\n  end\nend\n")
        .write("app/models/child_part.rb", "class ChildPart < BasePart\n  include Feature\nend\n")
        .write("app/models/never.rb", "if false\n  class Never < Feature\n  end\nend\n\nclass Ever\nend\n")
        .check_errors();
    assert!(!errors.iter().any(|e| e.contains("leaves out")), "{errors:#?}");
}
