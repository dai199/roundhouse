//! The Ruby half of `support/view_defs_app.rs`.

use super::view_defs_app::{TEST, app, tested};

#[test]
fn a_template_calls_the_methods_it_defines() {
    tested().run_test(TEST).assert_passes();
}

/// What a lambda would answer otherwise than the method keeps the report.
#[test]
fn a_def_that_is_no_lambda_is_reported() {
    for template in [
        // Defined where the branch runs.
        "<% if @names.any? %><% def one = 1 %><% end %><%= one %>\n",
        "<% def each_name\n  yield 1\nend %><% each_name { |n| } %>\n",
        // Before its `def`, Ruby has no such method.
        "<%= one %><% def one = 1 %>\n",
        "<% def two = one + 1 %><% def one = 1 %><%= two %>\n",
        // The method asks for a helper of the name, the lambda would read the local.
        "<% title = 1 %><% def shown = title %><%= shown %>\n",
        "<% def last_of(first = 1, last) = last %><%= last_of(2) %>\n",
        // Markup or text, as it runs.
        "<% def shown(name) = name ? content_tag(:b, name) : \"<none>\" %><%= shown(nil) %>\n",
        "<% def shown(name) = truncate(name) %><%= shown(\"a\") %>\n",
    ] {
        let (_tree, errors) = app(template).emit(roundhouse::project::BuildTarget::Ruby);
        assert!(errors.iter().any(|e| e.contains("nested def")), "{template}: {errors:#?}");
    }
}
