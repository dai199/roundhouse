//! A model that loads a file from an `autoload_lib` ignored directory with
//! `require_relative`. Zeitwerk skips the directory, Ruby loads the file
//! when it loads the model, and the model calls the module the file
//! defines.

use super::emit_and_run;

pub const FILE_STAMP: &str = r#"module Stamps
  module FileStamp
    def self.of(name)
      "stamp:#{name}"
    end
  end
end
"#;

pub fn overlay() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "config/application.rb",
            "    config.autoload_lib(ignore: %w[assets tasks])\n",
            "    config.autoload_lib(ignore: %w[assets tasks stamps])\n",
        )
        .write("lib/stamps/file_stamp.rb", FILE_STAMP)
        .edit(
            "app/models/article.rb",
            "class Article < ApplicationRecord\n",
            "require_relative \"../../lib/stamps/file_stamp\"\n\nclass Article < ApplicationRecord\n  def stamp\n    Stamps::FileStamp.of(title)\n  end\n\n",
        )
}

pub const ASSERTIONS: &str = "puts Article.new(title: \"Dune\").stamp\n";

pub const EXPECTED: &str = "stamp:Dune\n";
