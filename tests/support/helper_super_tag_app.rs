//! A helper overriding a framework helper and calling `super` (lobsters' `ApplicationHelper#tag`, which defaults
//! `open` to true) reaches the framework's: a helper module is module functions here, with no superclass to send it
//! to. Shared by `emit_and_run::helper_super_tag` (ruby) and `spinel_toolchain::helper_super_tag` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/helper_super_tags_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write(
            "app/helpers/application_helper.rb",
            "module ApplicationHelper\n  def tag(name = nil, options = nil, open = true, escape = true)\n    super\n  end\nend\n",
        )
        .edit(
            "app/views/articles/index.html.erb",
            "<%= turbo_stream_from \"articles\" %>\n",
            "<%= turbo_stream_from \"articles\" %>\n<p id=\"self\"><%= tag :link, href: \"/s/1\", rel: \"self\" %></p>\n<p id=\"classes\"><%= tag :hr, class: { rule: true, gone: false } %></p>\n<p id=\"tagger\"><%= Tagger.new.tag { \"t\" } %></p>\n",
        )
        .write("app/models/tagger.rb", "class Tagger\n  def tag\n    yield\n  end\nend\n")
        .write(
            TEST,
            r#"require "test_helper"

class HelperSuperTagsControllerTest < ActionDispatch::IntegrationTest
  test "a helper's super reaches the framework helper" do
    get articles_url
    assert_response :success
    assert_includes response.body, %(<p id="self"><link href="/s/1" rel="self"></p>)
    assert_includes response.body, %(<p id="classes"><hr class="rule"></p>)
    assert_includes response.body, %(<p id="tagger">t</p>)
  end
end
"#,
        )
}
