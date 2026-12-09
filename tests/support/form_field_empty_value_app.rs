//! A submit's `name:`, `type:` or `value:` takes the default's place, as Rails' `update` of its `{ type, name,
//! value }` does: `name: "preview"` wrote both `name="commit"` and `name="preview"`.
//!
//! A field whose record holds `""` writes `value=""`, as Rails' `tag` does for any value but nil. lobsters' story
//! form left `value` off its empty URL and title. A NOT NULL column with no default keeps omitting it: its `""`
//! stands for the nil a new record holds in Rails. Shared by `emit_and_run::form_field_empty_value` (ruby) and
//! `spinel_toolchain::form_field_empty_value` (the Spinel lane).

use super::emit_and_run;

pub const SCHEMA: &str = "ActiveRecord::Schema.define do\ncreate_table(:entries) { |t| t.string :url, default: \"\"; t.string :note; t.string :code, null: false }\nend\n";

pub const MODEL: &str = "class Entry < ActiveRecord::Base\nend\n";

pub const FIELDS: &str = r#"<%= form_with model: @entry, url: "/" do |form| %>
<label></label><%= form.text_field :url %>
<%= form.text_field :note %>
<%= form.email_field :note %>
<%= form.hidden_field :url %>
<%= form.text_field :code %>
<%= form.submit "Preview", class: "p", name: "preview" %>
<%= form.submit "Go", name: nil, type: "button" %>
<% end %>"#;

pub const EXPECTED: &str = r##"<label></label><input type="text" value="" name="entry[url]" id="entry_url" />
<input type="text" value="" name="entry[note]" id="entry_note" />
<input type="email" value="" name="entry[note]" id="entry_note" />
<input type="hidden" value="" name="entry[url]" id="entry_url" />
<input type="text" name="entry[code]" id="entry_code" />
<input type="submit" name="preview" value="Preview" class="p" data-disable-with="Preview" />
<input type="button" value="Go" data-disable-with="Go" />
"##;

pub const RECORD: &str = r#"Entry.new(note: "")"#;

pub const FIELDS_OF: &str = r#"def fields_of(html)
  html[html.index("<label")...html.index("</form>")]
end
"#;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
        .write("app/models/entry.rb", MODEL)
        .write("app/controllers/pages_controller.rb", &format!("class PagesController < ActionController::Base\n  def form\n    @entry = {RECORD}\n  end\nend\n"))
        .write("app/views/pages/form.html.erb", FIELDS)
}

pub fn script() -> String {
    format!(
        r##"{FIELDS_OF}fields = fields_of(Views::Pages.form({RECORD}))
raise "fields: #{{fields.inspect}}" unless fields == {EXPECTED:?}
puts "empty value passed"
"##
    )
}
