//! `Model.insert_all!` on a table whose only bulk-write obstacle is a CHECK
//! constraint stays unlowered and reaches the runtime's single atomic INSERT
//! (`runtime/ruby/active_record/connection.rb` `insert_all!` -> `_insert_rows`).
//! Shared by the Ruby/Rails oracle lane (`emit_and_run/insert_all_check.rs`)
//! and the native Spinel lane (`spinel_toolchain/insert_all_check.rs`).

use super::emit_and_run;

pub const SCHEMA: &str = r#"ActiveRecord::Schema[8.1].define do
  create_table "posts", force: :cascade do |t|
    t.string "title", null: false
    t.integer "rank", default: 0, null: false
    t.datetime "created_at"
    t.datetime "updated_at"
    t.check_constraint "rank >= 0", name: "posts_rank_non_negative"
  end
end
"#;

pub const MODEL: &str = r#"class Post < ActiveRecord::Base
  scope :recent, -> { all }
  validates :title, presence: true
end
"#;

/// Calls `Post.insert_all!` in the shapes `scope_chain` previously refused
/// (1-arg default returning and 2-arg literal `returning:`), plus the runtime
/// option forms (`returning: false`, `record_timestamps: false`) so CRuby,
/// Spinel, and Rails 8.1.4 execute the same compiled service.
pub const SERVICE: &str = r#"class PostBulk
  def self.verify
    lines = []

    begin
      Post.insert_all!([{ "title" => "bad", "rank" => -1 }])
    rescue ActiveRecord::StatementInvalid => e
      lines << "single_bad:#{e.class.name}:#{e.is_a?(ActiveRecord::CheckViolation)}:#{Post.count}"
    end

    begin
      Post.insert_all!([{ title: "ok", rank: 1 }, { title: "bad", rank: -1 }])
    rescue ActiveRecord::StatementInvalid => e
      lines << "batch_bad:#{e.class.name}:#{Post.count}"
    end

    Post.transaction do
      Post.create!(title: "outer", rank: 5)
      begin
        Post.transaction(requires_new: true) do
          Post.insert_all!([{ "title" => "inner_bad", "rank" => -1 }])
        end
      rescue ActiveRecord::StatementInvalid => e
        lines << "savepoint:#{e.class.name}:#{Post.count}"
      end
    end
    lines << "after_outer:#{Post.count}"
    Post.delete_all

    r_default = Post.insert_all!([{ title: "first", rank: 1 }, { title: "second", rank: 2 }])
    lines << "default:#{r_default.class.name}:#{r_default.columns.join(",")}:#{r_default.rows.length}:#{Post.count}"
    all_stamped = Post.all.all? { |p| !p.created_at.nil? && !p.updated_at.nil? }
    lines << "default_ts:#{all_stamped}"

    r_cols = Post.insert_all!([{ title: "third", rank: 3 }], returning: %w[title rank])
    lines << "ret_cols:#{r_cols.columns.join(",")}:#{r_cols.rows.map { |r| r.join(":") }.join(";")}"

    r_false = Post.insert_all!([{ title: "fourth", rank: 4 }], returning: false)
    lines << "ret_false:#{r_false.columns.length}:#{r_false.rows.length}:#{Post.count}"

    Post.insert_all!([{ title: "no_ts", rank: 5 }], record_timestamps: false)
    no_ts = Post.find_by(title: "no_ts")
    lines << "no_ts:#{no_ts.created_at.nil?}:#{no_ts.updated_at.nil?}"

    Post.insert_all!([{ title: "default_rank" }])
    lines << "default_rank:#{Post.find_by(title: "default_rank").rank}"

    lines.join("\n")
  end
end
"#;

pub const EXPECTED: &str = "\
single_bad:ActiveRecord::CheckViolation:true:0\n\
batch_bad:ActiveRecord::CheckViolation:0\n\
savepoint:ActiveRecord::CheckViolation:1\n\
after_outer:1\n\
default:ActiveRecord::Result:id:2:2\n\
default_ts:true\n\
ret_cols:title,rank:third:3\n\
ret_false:0:0:4\n\
no_ts:true:true\n\
default_rank:0\n";

pub const DRIVER: &str = "puts PostBulk.verify\n";

pub fn overlay() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("app/models/post.rb", MODEL)
        .write("app/services/post_bulk.rb", SERVICE)
}
