//! `record.clone` shares the original's attributes, as Rails' `ActiveRecord::Core#clone` does (a shallow copy that
//! holds the same `@attributes`). lobsters' `SettingsController#update` rolls the session token on
//! `@edit_user = @user.clone` and stores `@user.session_token`; with a copy of its own, the stored token was stale
//! and the user was signed out. Shared by `emit_and_run::record_clone` (ruby) and `spinel_toolchain::record_clone`.

use super::emit_and_run;

pub const SCHEMA: &str = "ActiveRecord::Schema.define do\ncreate_table(:accounts) { |t| t.string :token, null: false; t.string :note }\ncreate_table(:notes) { |t| t.string :body }\ncreate_table(:profiles) { |t| t.string :note }\ncreate_table(:members) { |t| t.string :name; t.string :type }\ncreate_table(:tags) { |t| t.string :label }\nend\n";

pub const ACCOUNT: &str = r#"class Account < ActiveRecord::Base
  def roll_token
    self.token = token + "!"
  end


  def self.edited(id)
    account = Account.find(id)
    copy = account.clone
    copy.roll_token
    copy.save
    account.note = "back"
    [account, copy]
  end

  def self.chained(id)
    first = Account.find(id).clone
    second = first.clone
    second.token = "third"
    first
  end
end
"#;

/// Cloned only through an implicit self; its writers include a `yield` straight into a column ivar, and two names
/// (`note=`, `note_3d`) that spell out alike.
pub const PROFILE: &str = r#"class Profile < ActiveRecord::Base
  def copy
    clone
  end

  def note_from
    @note = yield
  end

  def note_3d
    @note = "spelled"
  end
end
"#;

pub const MEMBER: &str = "class Member < ActiveRecord::Base\nend\n";

/// A table-less STI subclass: only it is cloned.
pub const SPECIAL: &str = r#"class Special < Member
  def self.pair(id)
    original = Special.find(id)
    [original, original.clone]
  end
end
"#;

/// A bare `clone` in a class method copies the class, not a record.
pub const TAG: &str = r#"class Tag < ActiveRecord::Base
  def self.copied_class
    clone
  end
end
"#;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n")
        .write("app/models/account.rb", ACCOUNT)
        .write("app/models/note.rb", "class Note < ActiveRecord::Base\nend\n")
        .write("app/models/profile.rb", PROFILE)
        .write("app/models/member.rb", MEMBER)
        .write("app/models/special.rb", SPECIAL)
        .write("app/models/tag.rb", TAG)
}

pub fn script() -> String {
    r##"a = Account.create(token: "t", note: "n")
pair = Account.edited(a.id)
orig = pair[0]
copy = pair[1]
raise "the original reads the copy's write: #{orig.token.inspect}" unless orig.token == "t!"
raise "the copy reads the original's write: #{copy.note.inspect}" unless copy.note == "back"
raise "a clone is its own object" if orig.equal?(copy)
raise "saved: #{Account.find(a.id).token.inspect}" unless Account.find(a.id).token == "t!"
raise "a clone of a clone shares too" unless Account.chained(a.id).token == "third"
other = Account.create(token: "u", note: "m")
other.roll_token
raise "an unrelated record: #{a.token.inspect}" unless a.token == "t"
pr = Profile.create(note: "p")
pc = pr.copy
pc.note_from { "yielded" }
raise "an implicit-self clone shares, through a yielding ivar writer: #{pr.note.inspect}" unless pr.note == "yielded"
pr.note_3d
raise "a writer named like another's spelled-out name keeps its own body: #{pc.note.inspect}" unless pc.note == "spelled"
pr.note = "assigned"
raise "and the setter keeps its own: #{pc.note.inspect}" unless pc.note == "assigned"
sp = Special.create(name: "s")
pair = Special.pair(sp.id)
so = pair[0]
sc = pair[1]
sc.name = "from copy"
raise "an STI subclass's original reads its clone's write: #{so.name.inspect}" unless so.name == "from copy"
so.name = "from original"
raise "and its clone reads the original's: #{sc.name.inspect}" unless sc.name == "from original"
loaded = Special.find(sp.id)
raise "a fresh find is its own record: #{loaded.name.inspect}" unless loaded.name == "s"
puts "record clone passed"
"##
    .to_string()
}
