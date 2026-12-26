//! `insert_all` from a service on tables with a partial unique index (#1945). `EXPECTED` is Active Record 8.1.4's on
//! the same source, over SQLite (`emit_and_run::insert_all_partial_index` runs it there too).

use super::emit_and_run;

pub const SCHEMA: &str = r##"ActiveRecord::Schema[8.1].define do
  create_table "members", force: :cascade do |t|
    t.string "email"
    t.integer "active"
    t.index ["email"], name: "members_active", unique: true, where: "active = 1"
  end
  create_table "seats", force: :cascade do |t|
    t.string "code", null: false
    t.boolean "live", default: true, null: false
    t.datetime "gone_at"
    t.index ["code"], name: "seats_gone", unique: true, where: "gone_at IS NOT NULL"
    t.index ["code"], name: "seats_live", unique: true, where: "live = TRUE"
  end
  create_table "parcels", force: :cascade do |t|
    t.string "type"
    t.string "label", null: false
    t.integer "status", default: 0
    t.integer "tenant_id"
    t.index ["label"], name: "parcels_open", unique: true, where: "status = 0"
  end
end
"##;

pub const MEMBER: &str = "class Member < ActiveRecord::Base\nend\n";
pub const SEAT: &str = "class Seat < ActiveRecord::Base\n  def self.stock(rows) = Seat.insert_all(rows)\nend\n";
pub const PARCEL: &str = "class Parcel < ActiveRecord::Base\n  default_scope { where(tenant_id: 7) }\n  enum :status, { open: 0, sent: 1 }\nend\n";
pub const SPECIAL: &str = "class SpecialParcel < Parcel\nend\n";

pub const SERVICE: &str = r##"class PartialImport
  def self.members
    lines = []
    Member.create!(email: "a@b", active: 1)
    lines << "outside: #{Member.insert_all([{ email: "a@b", active: 0 }]).rows.length} #{Member.count}"
    lines << "inside: #{Member.insert_all([{ email: "a@b", active: 1 }]).rows.length} #{Member.count}"
    Member.insert_all([{ email: "a@b", active: nil }])
    lines << "nil: #{Member.count}"
    Member.insert_all([{ email: "a@b" }])
    lines << "no column: #{Member.count}"
    Member.insert_all([{ email: nil, active: 1 }, { email: nil, active: 1 }])
    lines << "nil key: #{Member.count}"
    Member.insert_all([{ email: "z", active: 1 }, { email: "z", active: 1 }, { email: "z", active: 0 }])
    lines << "one batch: #{Member.where(email: "z").order(:id).pluck(:active).inspect}"
    Member.insert_all([{ email: "t", active: "1" }, { email: "t", active: "1 x" }, { email: "t", active: 1.7 }])
    lines << "cast: #{Member.where(email: "t").pluck(:active).inspect}"
    lines
  end

  def self.seen = Seat.order(:id).map { |seat| [seat.code, seat.live, seat.gone_at.nil?] }.inspect

  def self.seats
    lines = []
    Seat.create!(code: "x")
    Seat.insert_all([{ code: "x" }])
    lines << "default: #{seen}"
    Seat.insert_all([{ code: "x", live: false }, { code: "x", live: false }])
    lines << "false: #{seen}"
    Seat.stock([{ code: "x", live: true }, { code: "y", live: "1" }, { code: "y", live: 1 }])
    lines << "true: #{seen}"
    now = Time.utc(2026, 1, 2)
    Seat.insert_all([{ code: "x", live: false, gone_at: now }, { code: "x", live: false, gone_at: now }])
    lines << "second index: #{Seat.where(code: "x").count}"
    lines
  end

  def self.parcels
    SpecialParcel.insert_all([{ label: "p" }, { label: "p" }])
    Parcel.insert_all([{ label: "p", status: :sent }, { label: "p", status: :open }])
    ["parcels: #{Parcel.order(:id).pluck(:type, :label, :status, :tenant_id).inspect}"]
  end

  def self.upserts
    lines = []
    Member.delete_all
    Member.create!(email: "u", active: 1)
    Member.upsert_all([{ email: "u", active: 0 }], unique_by: :members_active)
    lines << "upsert outside: #{Member.order(:id).pluck(:email, :active).inspect}"
    Member.upsert_all([{ email: "u" }, { email: "v" }], unique_by: :email)
    lines << "upsert no column: #{Member.order(:id).pluck(:email, :active).inspect}"
    Member.upsert_all([{ email: "u", active: 1 }, { email: "w", active: nil }], unique_by: :email)
    lines << "upsert inside: #{Member.order(:id).pluck(:email, :active).inspect}"
    lines
  end

  def self.all = members + seats + parcels + upserts
end
"##;

pub const EXPECTED: &str = r##"outside: 1 2
inside: 0 2
nil: 3
no column: 4
nil key: 6
one batch: [1, 0]
cast: [1]
default: [["x", true, true]]
false: [["x", true, true], ["x", false, true], ["x", false, true]]
true: [["x", true, true], ["x", false, true], ["x", false, true], ["y", true, true]]
second index: 4
parcels: [["SpecialParcel", "p", "open", 7], [nil, "p", "sent", 7]]
upsert outside: [["u", 1], ["u", 0]]
upsert no column: [["u", 1], ["u", 0], ["u", nil], ["v", nil]]
upsert inside: [["u", 1], ["u", 0], ["u", nil], ["v", nil], ["w", nil]]
"##;

pub const DRIVER: &str = "PartialImport.all.each { |line| puts line }\n";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("app/models/member.rb", MEMBER)
        .write("app/models/seat.rb", SEAT)
        .write("app/models/parcel.rb", PARCEL)
        .write("app/models/special_parcel.rb", SPECIAL)
        .write("app/services/partial_import.rb", SERVICE)
}
