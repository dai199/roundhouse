//! `TypeID` on Spinel is the shared port (`runtime/ruby/typeid.rb`), which `emit_and_run::spinel_unknown_gem` no
//! longer refuses as a constant of an unknown gem: the program that names it runs.

use super::emit_and_run;

#[test]
#[ignore = "requires the Spinel toolchain, run in its CI lane"]
fn a_typeid_mints_on_spinel() {
    emit_and_run::real_blog()
        .edit("Gemfile.lock", "  specs:\n", "  specs:\n    typeid (0.2.2)\n")
        .edit("Gemfile.lock", "DEPENDENCIES\n", "DEPENDENCIES\n  typeid\n")
        .write("app/models/minter.rb", "class Minter\n  def self.call\n    TypeID.new(\"user\").to_s\n  end\nend\n")
        .run_spinel("t = Minter.call\nraise \"minted #{t.inspect}\" unless t.start_with?(\"user_\") && t.length == 31\nputs \"typeid passed\"\n")
        .assert_passes();
}
