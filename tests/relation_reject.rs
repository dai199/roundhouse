//! `Model.where(...).reject { … }`: Rails delegates `reject` to the
//! relation's loaded records and answers an Array, as `filter` does. The
//! runtime Relation had `filter` but no `reject` (#2466).

#[path = "support/emit_and_run.rs"]
mod emit_and_run;

const CONTRACT: &str = r#"
Device.create!(name: "a", stock: true, managed: true)
Device.create!(name: "b", stock: false, managed: true)
Device.create!(name: "c", stock: false, managed: false)
Device.create!(name: "d", stock: false, managed: true)
raise "symbol proc: #{Device.managed_in_use_count}" unless Device.managed_in_use_count == 2
names = Device.managed_in_use_names
raise "block: #{names.inspect}" unless names == ["b", "d"]
raise "empty" unless Device.where(name: "zzz").reject { |d| d.stock }.empty?
puts "relation reject passed"
"#;

fn app() -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n")
        .write(
            "app/models/device.rb",
            "class Device < ApplicationRecord\n  def self.managed_in_use_count\n    where(managed: true).reject(&:stock?).size\n  end\n\n  def self.managed_in_use_names\n    where(managed: true).order(:name).reject { |d| d.stock }.map(&:name)\n  end\nend\n",
        )
        .write(
            "db/schema.rb",
            "ActiveRecord::Schema.define do\n  create_table :devices do |t|\n    t.string :name, null: false\n    t.boolean :stock, null: false, default: false\n    t.boolean :managed, null: false, default: false\n  end\nend\n",
        )
}

#[test]
fn reject_on_a_relation_answers_the_records_the_block_refuses() {
    app().run_ruby(CONTRACT).assert_passes();
}

#[test]
#[ignore = "requires the Spinel toolchain"]
fn reject_on_a_relation_answers_the_records_the_block_refuses_on_spinel() {
    let script = format!(
        "Db.configure(\":memory:\")\nSchema.statements.each {{ |sql| Db.exec(sql) }}\nActiveRecord.adapter = SqliteAdapter\n{CONTRACT}"
    );
    app().run_spinel_with_rbs(&script).assert_passes();
}
