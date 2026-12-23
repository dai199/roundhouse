use super::emit_and_run;

#[test]
fn takeover_probe_travel_to_a_date() {
    let test = r#"require "test_helper"

class ArticleTest < ActiveSupport::TestCase
  test "a date" do
    travel_to Date.new(2004, 11, 24)
    assert_equal "2004-11-24", Time.current.to_date.to_s
    travel_back
  end
end
"#;
    emit_and_run::real_blog().write("test/models/article_test.rb", test).run_test("test/models/article_test.rb").assert_passes();
}

#[test]
fn takeover_probe_broadcast_render_to_several_streamables() {
    emit_and_run::real_blog()
        .write("app/models/announcer.rb", "class Announcer\n  def self.tell(html)\n    Turbo::StreamsChannel.broadcast_render_to(\"boards\", :page, html: html)\n  end\nend\n")
        .run_ruby("Announcer.tell(\"<p>hi</p>\")\nputs \"rendered\"\n")
        .assert_passes();
}
