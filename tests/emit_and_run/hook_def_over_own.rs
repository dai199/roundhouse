//! The Ruby lane of `support/hook_def_over_own_app.rs`.

use super::hook_def_over_own_app::{app, script};

#[test]
fn an_included_def_replaces_the_includers_def_above_the_include() {
    app().run_ruby(&script()).assert_passes();
}

#[test]
fn an_included_def_replaces_a_controllers_def_above_the_include() {
    app()
        .run_ruby(
            r##"def body_of(path)
  _status, _headers, body = Main.run_rack("REQUEST_METHOD" => "GET", "PATH_INFO" => path, "QUERY_STRING" => "", "rack.input" => StringIO.new(""))
  text = +""
  body.each { |part| text << part }
  text
end
got = [body_of("/before"), body_of("/after")]
raise got.inspect unless got == ['{"label":"concern","saved":"own"}', '{"label":"own"}']
"##,
        )
        .assert_passes();
}
