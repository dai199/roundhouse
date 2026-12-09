//! A controller reads `params` by String key, so a Symbol key is written as a String: `params[:"p\0007"]` must read
//! the key `"p\u00007"`, not `"p\a"`, under `[]`, `fetch` and `dig` alike. Ruby reads `\0` with up to two more
//! octal digits as one escape, so the NUL before the `7` is written `\000`.

use super::emit_and_run;

const CONTROLLER: &str = r#"class LookupsController < ApplicationController
  def read
    params[:"p\0007"].dig("leaf")
  end

  def fetched
    params.fetch(:"p\0007").fetch("leaf")
  end

  def dug
    params.dig(:"p\0007", "leaf")
  end
end
"#;

/// What Rails 8.1.4 answers for each lookup: the first key's entry.
const SCRIPT: &str = r#"require File.expand_path("app/controllers/lookups_controller", Dir.pwd)
controller = LookupsController.new
controller.params = { "p\0007" => { "leaf" => 4 }, "p\a" => { "leaf" => 8 } }
got = [controller.read, controller.fetched, controller.dug]
raise "lookups #{got.inspect}" unless got == [4, 4, 4]
puts "params key passed"
"#;

#[test]
fn a_symbol_params_key_keeps_the_digit_after_a_nul() {
    let run = emit_and_run::real_blog().write("app/controllers/lookups_controller.rb", CONTROLLER).run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("params key passed"), "{}", run.stdout);
}
