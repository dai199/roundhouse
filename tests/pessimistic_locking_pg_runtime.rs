//! `lock!` / `with_lock` take a row lock on PostgreSQL, as Rails does.
//!
//! Rails' `lock!` reloads with `SELECT … FOR UPDATE` (or the clause it
//! is given), so a second `with_lock` on the same row waits for the
//! first transaction to commit and then reads its write. SQLite has no
//! row locks and its single writer already serializes the transaction
//! (tests/pessimistic_locking.rs); on PostgreSQL the lock is what makes
//! a read-check-write inside `with_lock` safe. These run on the Ruby
//! target; the Spinel tree ships the same runtime (connection.rb's
//! reopen), checked in tests/postgresql_spinel_target.rs.
//!
//! The SQLite case needs nothing. The PostgreSQL probes compare the
//! emitted program with native Rails on the server ROUNDHOUSE_PG_TEST_URL
//! names, and pass without running when it is unset
//! (tests/support/pg_probe.rs).
#[path = "support/emit_and_run.rs"]
mod emit_and_run;
#[path = "support/pg_probe.rs"]
mod pg_probe;

/// On SQLite `lock!` is the reload it always was: one SELECT, no lock
/// clause, whatever clause it is given.
#[test]
fn lock_adds_no_statement_or_clause_on_sqlite() {
    let app = emit_and_run::empty_app()
        .write(
            "app/models/application_record.rb",
            "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n",
        )
        .write(
            "db/schema.rb",
            "ActiveRecord::Schema[8.1].define(version: 1) do\n  create_table \"widgets\", force: :cascade do |t|\n    t.string \"name\"\n    t.integer \"revision\", default: 1, null: false\n  end\nend\n",
        )
        .write("app/models/widget.rb", "class Widget < ApplicationRecord\nend\n")
        .write("config/routes.rb", "Rails.application.routes.draw do\nend\n");
    let run = app.run_ruby(
        r#"
widget = Widget.create!(name: "a")
plain = Db.capture_sql { widget.lock! }
shared = Db.capture_sql { widget.lock!("FOR SHARE") }
block = Db.capture_sql { widget.with_lock { widget.revision } }
locking = (plain + shared + block).select { |sql| sql.include?(" FOR ") }
raise "SQLite took a row lock: #{locking.inspect}" unless locking.empty?
raise "lock! should be one SELECT on SQLite: #{plain.inspect}" unless plain.length == 1
raise "lock!(String) should be one SELECT on SQLite: #{shared.inspect}" unless shared.length == 1
puts "sqlite lock! takes no row lock"
"#,
    );
    run.assert_passes();
    assert!(run.stdout.contains("sqlite lock! takes no row lock"), "{}", run.stdout);
}

const STRUCTURE: &str = r#"CREATE TABLE articles (
    id bigserial NOT NULL,
    title character varying,
    revision integer DEFAULT 1 NOT NULL,
    CONSTRAINT articles_pkey PRIMARY KEY (id)
);

CREATE TABLE "groups" (
    id bigserial NOT NULL,
    name character varying,
    CONSTRAINT groups_pkey PRIMARY KEY (id)
);
"#;

const DATABASE_YML: &str = r#"default: &default
  adapter: postgresql
  encoding: unicode

test:
  <<: *default
  database: rh_spec_row_locking
"#;

const APPLICATION_RECORD: &str = r#"class ApplicationRecord < ActiveRecord::Base
  self.abstract_class = true
end
"#;

const ARTICLE: &str = r#"class Article < ApplicationRecord
end
"#;

/// `groups` is an SQL keyword (window frames), so the lock's SELECT must
/// quote it, as `_table_sql` does (PostgreSQL itself accepts it bare,
/// so the probe checks the statement's text). Ingest refuses a keyword in an explicit
/// `self.table_name`, so the keyword comes from the model's own name.
const GROUP: &str = r#"class Group < ApplicationRecord
end
"#;

/// The lock clause each form sends, counted off `sql.active_record`.
const SQL_PROBE: &str = r##"class LockSqlProbe
  def self.clauses
    sql = []
    sub = ActiveSupport::Notifications.subscribe("sql.active_record") { |*, payload| sql << payload[:sql] }
    yield
    ActiveSupport::Notifications.unsubscribe(sub)
    quoted = sql.count { |s| s.include?("FOR UPDATE") && s.include?('FROM "groups"') }
    "update=#{sql.count { |s| s.include?("FOR UPDATE") }} share=#{sql.count { |s| s.include?("FOR SHARE") }} quoted=#{quoted}"
  end

  def self.lines
    out = []
    article = Article.create!(title: "a", revision: 1)
    Article.where(id: article.id).update_all(title: "b")
    out << "lock!: #{clauses { Article.transaction { article.lock! } }} title=#{article.title}"
    out << "with_lock: #{clauses { article.with_lock { article.revision } }}"
    out << "with_lock share: #{clauses { article.with_lock("FOR SHARE") { article.revision } }}"
    out << "lock! nowait: #{clauses { Article.transaction { article.lock!("FOR UPDATE NOWAIT") } }}"
    out << "lock! false: #{clauses { Article.transaction { article.lock!(false) } }}"
    out << "new record: #{clauses { Article.new(title: "c").lock! }}"
    group = Group.create!(name: "a")
    out << "keyword table: #{clauses { group.with_lock { group.name } }}"
    out
  end
end
"##;

const SQL_EXPECTED: [&str; 7] = [
    "lock!: update=1 share=0 quoted=0 title=b",
    "with_lock: update=1 share=0 quoted=0",
    "with_lock share: update=0 share=1 quoted=0",
    "lock! nowait: update=1 share=0 quoted=0",
    "lock! false: update=0 share=0 quoted=0",
    "new record: update=0 share=0 quoted=0",
    "keyword table: update=1 share=0 quoted=1",
];

/// Two clients edit the same article from the revision they both read
/// (1). The first holds `with_lock` while it decides; the second's
/// `with_lock` waits for it, then sees revision 2 and refuses, the 409
/// a Rails app answers. Without the row lock both read revision 1 and
/// both write.
const RACE_PROBE: &str = r##"class LockRaceProbe
  def self.edit(id, seen, title, events, locked, pause)
    Db.with_connection do
      article = Article.find(id)
      article.with_lock do
        events << "#{title} reads revision #{article.revision}"
        locked << true
        sleep(pause)
        if article.revision == seen
          article.update!(title: title, revision: article.revision + 1)
          "updated"
        else
          "conflict"
        end
      end
    end
  end

  def self.lines
    article = Article.create!(title: "draft", revision: 1)
    events = Queue.new
    locked = Queue.new
    first = Thread.new { edit(article.id, 1, "first", events, locked, 0.5) }
    locked.pop
    second = Thread.new { edit(article.id, 1, "second", events, locked, 0) }
    results = [first.value, second.value]
    order = []
    order << events.pop until events.empty?
    article.reload
    ["results: #{results.join(" ")}", "order: #{order.join(", ")}", "row: #{article.title} r#{article.revision}"]
  end
end
"##;

const RACE_EXPECTED: [&str; 3] = [
    "results: updated conflict",
    "order: first reads revision 1, second reads revision 2",
    "row: first r2",
];

/// `FOR UPDATE SKIP LOCKED` on a row another transaction holds reads no
/// row, and Rails' locked `find_by!` raises RecordNotFound rather than
/// letting the caller go on without the lock.
const SKIP_PROBE: &str = r##"class LockSkipProbe
  def self.lines
    article = Article.create!(title: "held", revision: 1)
    locked = Queue.new
    done = Queue.new
    holder = Thread.new do
      Db.with_connection do
        Article.find(article.id).with_lock do
          locked << true
          done.pop
        end
      end
    end
    locked.pop
    outcome = begin
      Db.with_connection do
        Article.transaction { article.lock!("FOR UPDATE SKIP LOCKED") }
        "locked"
      end
    rescue ActiveRecord::RecordNotFound => e
      "#{e.class} couldnt_find=#{e.message.start_with?("Couldn't find Article")}"
    end
    done << true
    holder.join
    free = Db.with_connection { Article.transaction { article.lock!("FOR UPDATE SKIP LOCKED") }.title }
    ["held: #{outcome}", "free: #{free}"]
  end
end
"##;

const SKIP_EXPECTED: [&str; 2] = ["held: ActiveRecord::RecordNotFound couldnt_find=true", "free: held"];

/// Native Rails has no `Db`: the emitted runtime's lease is Rails'
/// `with_connection`, which a thread gets on its own anyway.
const NATIVE_PRELUDE: &str = r#"module Db
  def self.with_connection
    ActiveRecord::Base.connection_pool.with_connection { yield }
  end
end
"#;

fn files(probe_path: &'static str, probe: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("roundhouse.yml", ""),
        ("config/database.yml", DATABASE_YML),
        ("config/routes.rb", "Rails.application.routes.draw do\nend\n"),
        ("db/structure.sql", STRUCTURE),
        ("app/models/application_record.rb", APPLICATION_RECORD),
        ("app/models/article.rb", ARTICLE),
        ("app/models/group.rb", GROUP),
        (probe_path, probe),
    ]
}

fn probe(name: &str, files: &[(&str, &str)], database: &str, class: &str, probe_load: &str) -> Option<(Vec<String>, Vec<String>)> {
    let app = files.iter().fold(emit_and_run::empty_app(), |app, (path, text)| app.write(path, text));
    let (emitted, errors) = app.emit(roundhouse::project::BuildTarget::Ruby);
    let real: Vec<_> = errors.iter().filter(|e| !e.contains("database_adapter not supported")).collect();
    assert!(real.is_empty(), "{real:?}");
    pg_probe::native_and_emitted(
        name,
        files,
        &emitted,
        database,
        class,
        &["app/models/application_record", "app/models/article", "app/models/group", probe_load],
    )
}

#[test]
fn lock_sends_rails_lock_clause_on_postgresql() {
    let files = files("app/models/lock_sql_probe.rb", SQL_PROBE);
    let Some((native, emitted)) = probe("row-lock-sql", &files, "rh_spec_row_lock_sql", "LockSqlProbe", "app/models/lock_sql_probe")
    else {
        return;
    };
    assert_eq!(native, SQL_EXPECTED, "native");
    assert_eq!(emitted, native, "emitted");
}

#[test]
fn concurrent_with_lock_waits_for_the_holder_on_postgresql() {
    let mut files = files("app/models/lock_race_probe.rb", RACE_PROBE);
    files.push(("native_prelude.rb", NATIVE_PRELUDE));
    let Some((native, emitted)) =
        probe("row-lock-race", &files, "rh_spec_row_lock_race", "LockRaceProbe", "app/models/lock_race_probe")
    else {
        return;
    };
    assert_eq!(native, RACE_EXPECTED, "native");
    assert_eq!(emitted, native, "emitted");
}

#[test]
fn skip_locked_on_a_held_row_raises_record_not_found_on_postgresql() {
    let mut files = files("app/models/lock_skip_probe.rb", SKIP_PROBE);
    files.push(("native_prelude.rb", NATIVE_PRELUDE));
    let Some((native, emitted)) =
        probe("row-lock-skip", &files, "rh_spec_row_lock_skip", "LockSkipProbe", "app/models/lock_skip_probe")
    else {
        return;
    };
    assert_eq!(native, SKIP_EXPECTED, "native");
    assert_eq!(emitted, native, "emitted");
}

/// The forms around the lock: outside a transaction, a clause refused while another transaction holds the row, and a
/// record with unsaved changes, which Rails refuses to reload over.
const FORMS_PROBE: &str = r##"class LockFormsProbe
  def self.outcome
    yield
  rescue => e
    "#{e.class}: #{e.message.lines.first.strip}"
  end

  def self.lines
    out = []
    article = Article.create!(title: "a", revision: 1)
    Article.where(id: article.id).update_all(title: "b")
    out << "outside: #{outcome { article.lock!.title }}"
    out << "answers self: #{article.lock!.equal?(article)}"
    article.title = "edited"
    out << "unsaved lock!: #{outcome { article.lock!.title }} title=#{article.title}"
    out << "unsaved with_lock: #{outcome { article.with_lock { article.title } }} title=#{article.title}"
    out << "unsaved lock!(false): #{outcome { article.lock!(false).title }}"
    article.revision = 9
    out << "two: #{outcome { article.lock!.title }}"
    article.reload
    out << "reloaded: #{outcome { article.with_lock { article.title } }}"
    article.title = "c"
    article.title = "b"
    out << "put back: #{outcome { article.lock!.title }}"
    article.update!(title: "saved")
    out << "saved: #{outcome { article.lock!.title }}"
    out << "new: #{outcome { Article.new(title: "n").lock!.title }}"
    out + held(article)
  end

  def self.held(article)
    locked = Queue.new
    done = Queue.new
    holder = Thread.new do
      Db.with_connection do
        Article.find(article.id).with_lock do
          locked << true
          done.pop
        end
      end
    end
    locked.pop
    out = ["nowait held: #{Db.with_connection { outcome { Article.transaction { article.lock!("FOR UPDATE NOWAIT").title } } }.split(":").first(3).join}"]
    out << "relation nowait held: #{Db.with_connection { outcome { Article.transaction { Article.lock("FOR UPDATE NOWAIT").find(article.id).title } } }.split(":").first(3).join}"
    done << true
    holder.join
    out
  end
end
"##;

const FORMS_EXPECTED: [&str; 12] = [
    "outside: b",
    "answers self: true",
    r#"unsaved lock!: RuntimeError: Locking a record with unpersisted changes is not supported. Use `save` to persist the changes, or `reload` to discard them explicitly. Changed attributes: "title". title=edited"#,
    r#"unsaved with_lock: RuntimeError: Locking a record with unpersisted changes is not supported. Use `save` to persist the changes, or `reload` to discard them explicitly. Changed attributes: "title". title=edited"#,
    r#"unsaved lock!(false): RuntimeError: Locking a record with unpersisted changes is not supported. Use `save` to persist the changes, or `reload` to discard them explicitly. Changed attributes: "title"."#,
    r#"two: RuntimeError: Locking a record with unpersisted changes is not supported. Use `save` to persist the changes, or `reload` to discard them explicitly. Changed attributes: "title", "revision"."#,
    "reloaded: b",
    "put back: b",
    "saved: saved",
    "new: n",
    "nowait held: ActiveRecordLockWaitTimeout",
    "relation nowait held: ActiveRecordLockWaitTimeout",
];

#[test]
fn lock_forms_answer_as_rails_does_on_postgresql() {
    let mut files = files("app/models/lock_forms_probe.rb", FORMS_PROBE);
    files.push(("native_prelude.rb", NATIVE_PRELUDE));
    let Some((native, emitted)) =
        probe("row-lock-forms", &files, "rh_spec_row_lock_forms", "LockFormsProbe", "app/models/lock_forms_probe")
    else {
        return;
    };
    assert_eq!(native, FORMS_EXPECTED, "native");
    assert_eq!(emitted, native, "emitted");
}
