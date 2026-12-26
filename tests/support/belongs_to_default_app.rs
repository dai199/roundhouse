//! `config.active_record.belongs_to_required_by_default = false`: only a `belongs_to` that says so needs its parent. The
//! setting was not read, and each one failed with "must exist". The expected values are Rails 8.1.4's.

use super::emit_and_run;

const SCHEMA: &str = r##"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "authors", force: :cascade do |t|
    t.string "name"
  end

  create_table "books", force: :cascade do |t|
    t.string "title"
    t.integer "author_id"
    t.integer "editor_id"
    t.integer "printer_id"
    t.integer "shelf_id"
  end
end
"##;

const SHELVED: &str = r##"module Shelved
  extend ActiveSupport::Concern

  included do
    belongs_to :shelf, class_name: "Author"
  end
end
"##;

const BOOK: &str = r##"class Book < ApplicationRecord
  include Shelved

  belongs_to :author
  belongs_to :editor, class_name: "Author", optional: false
  NEEDED = true
  belongs_to :printer, class_name: "Author", required: NEEDED, optional: true

  def self.missing(attributes)
    book = new(attributes)
    book.valid?
    book.errors.full_messages
  end
end
"##;

pub const SCRIPT: &str = r##"def same(label, got, want)
  raise "#{label}: #{got.inspect}, not #{want.inspect}" unless got == want
end

ann = Author.create!(name: "Ann")
same "none", Book.missing(title: "t"), ["Editor must exist", "Printer must exist"]
same "both", Book.missing(title: "t", editor: ann, printer: ann), []
book = Book.create!(title: "t", editor: ann, printer: ann)
same "saved", [Book.count, book.author], [1, nil]
puts "parents passed"
"##;

/// The app with `settings` in its `Application` class.
pub fn app(settings: &str) -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::Base\nend\n")
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
        .write("config/application.rb", &format!("require \"rails/all\"\n\nmodule Shop\n  class Application < Rails::Application\n{settings}  end\nend\n"))
        .write("db/schema.rb", SCHEMA)
        .write("app/models/concerns/shelved.rb", SHELVED)
        .write("app/models/author.rb", "class Author < ApplicationRecord\nend\n")
        .write("app/models/book.rb", BOOK)
}

pub const OFF: &str = "    config.load_defaults 8.1\n    config.active_record.belongs_to_required_by_default = false\n";
