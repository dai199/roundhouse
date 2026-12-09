//! A `<% coll.each_with_index do |x, i| %>` (or `times`, `each_slice`) block writes its markup into the page, as
//! `each` does: lobsters' hat requests page iterates `each_with_index`, and its forms rendered nothing. Shared by
//! `emit_and_run::template_iteration` (ruby) and `spinel_toolchain::template_iteration` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/template_iterations_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .edit(
            "app/views/articles/index.html.erb",
            "<%= turbo_stream_from \"articles\" %>\n",
            "<%= turbo_stream_from \"articles\" %>\n<% %w[a b c].each_with_index do |word, i| %><i class=\"ewi\"><%= i %>:<%= word %></i><% end %>\n<% 2.times do |n| %><i class=\"times\"><%= n %></i><% end %>\n<% [1, 2, 3].each_slice(2) do |pair| %><i class=\"slice\"><%= pair.join(\",\") %></i><% end %>\n<% vals = [] %>\n<% 2.times do |n|\n  next if n == 0\n  vals << n\nend %>\n<b class=\"vals\"><%= vals.join(\",\") %></b>\n<% %w[x y z].each_with_index do |w, i| %><% next if i == 1 %><u><%= w %></u><% end %>\n<% [1, 2, 3].each do |n| %><% break if n == 3 %><s><%= n %></s><% end %>\n<% word_list.each_with_index do |w, i| %><i class=\"helper\"><%= i %><%= w %></i><% end %>\n",
        )
        .write(
            "app/helpers/application_helper.rb",
            "module ApplicationHelper\n  def word_list\n    %w[p q]\n  end\nend\n",
        )
        .write(
            TEST,
            r#"require "test_helper"

class TemplateIterationsControllerTest < ActionDispatch::IntegrationTest
  test "an iteration block writes its markup into the page" do
    get articles_url
    assert_response :success
    assert_includes response.body, %(<i class="ewi">0:a</i><i class="ewi">1:b</i><i class="ewi">2:c</i>)
    assert_includes response.body, %(<i class="times">0</i><i class="times">1</i>)
    assert_includes response.body, %(<i class="slice">1,2</i><i class="slice">3</i>)
    assert_includes response.body, %(<b class="vals">1</b>)
    assert_includes response.body, %(<u>x</u><u>z</u>)
    assert_includes response.body, %(<s>1</s><s>2</s>\n)
    assert_includes response.body, %(<i class="helper">0p</i><i class="helper">1q</i>)
  end
end
"#,
        )
}
