//! A helper that answers a tag builder's markup, shared by `emit_and_run::helper_returned_tags` (ruby) and
//! `spinel_toolchain::helper_returned_tags` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/helper_tags_controller_test.rb";

/// A helper that answers a tag builder's markup (`image_tag`, `content_tag`) hands the view safe HTML, as Rails' do:
/// the view writes it as markup and `link_to` takes it as its body unescaped (lobsters' `avatar_img` inside
/// `inline_avatar_for`, and `content_tag(:a, how_long_ago_label(t))`'s `<time>`). A helper answering a plain String
/// is escaped there, as Rails escapes one, and so is one whose return is not known to be an element (an attribute),
/// and so is a helper handing back its argument or answering its own text on some branch. A helper only some of whose
/// branches are `.html_safe` is no element, nor is an app module's method named like a framework helper's
/// (`PreviewViewHelpers.image_tag`), nor a call given a block whose `break` answers it. A framework
/// helper's name an app helper defines (`mail_to`) is that helper's.
pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write(
            "app/helpers/articles_helper.rb",
            "module ArticlesHelper\n  def avatar(size)\n    image_tag(\"/a-#{size}.png\", class: \"avatar\", alt: \"\")\n  end\n\n  def linked_avatar(article)\n    link_to avatar(16), article_path(article), {tabindex: \"-1\"}\n  end\n\n  def stamp(label)\n    content_tag(:time, label, datetime: \"2026-01-01\")\n  end\n\n  def stamp_link(label)\n    content_tag(:a, stamp(label), href: \"/x\")\n  end\n\n  def plain(label)\n    \"<b>#{label}</b>\"\n  end\n\n  def plain_link\n    link_to plain(\"x\"), \"/y\"\n  end\n\n  def title_of(article)\n    article.title\n  end\n\n  def titled_link(article)\n    link_to title_of(article), \"/t\"\n  end\n\n  def label(text)\n    \"#{text}\"\n  end\n\n  def labeled_link\n    link_to label(\"<u>l</u>\"), \"/l\"\n  end\n\n  def identity(value)\n    value\n  end\n\n  def icon\n    image_tag(\"/i.png\", alt: \"\")\n  end\n\n  def wrapped_plain\n    link_to identity(plain(\"y\")), \"/wp\"\n  end\n\n  def mailed(value)\n    mail_to(value)\n  end\n\n  def mailed_link\n    link_to mailed(\"<m>\"), \"/mm\"\n  end\n\n  def pick(value, text, use)\n    use ? value : \"#{text}\"\n  end\n\n  def picked_link\n    link_to pick(icon, \"<p>\", false), \"/pk\"\n  end\n\n  def replace(value, text)\n    value = \"#{text}\"\n    value\n  end\n\n  def replaced_link\n    link_to replace(icon, \"<r>\"), \"/rp\"\n  end\n\n  def mixed(flag, text)\n    flag ? \"<b>ok</b>\".html_safe : \"#{text}\"\n  end\n\n  def mixed_link\n    link_to mixed(false, \"<x>\"), \"/mx\"\n  end\n\n  def caption(value)\n    PreviewViewHelpers.image_tag(value)\n  end\n\n  def captioned_link\n    link_to caption(\"<c>\"), \"/cp\"\n  end\n\n  def yielding_icon\n    yield\n    image_tag(\"/y.png\", alt: \"\")\n  end\n\n  def yield_linked(text)\n    link_to(yielding_icon { break text }, \"/yb\")\n  end\nend\n",
        )
        .write("app/models/preview_view_helpers.rb", "module PreviewViewHelpers\n  def self.image_tag(value)\n    \"#{value}\"\n  end\nend\n")
        .write("app/helpers/comments_helper.rb", "module CommentsHelper\n  def mail_to(value)\n    \"#{value}\"\n  end\nend\n")
        .edit(
            "app/views/articles/index.html.erb",
            "<%= turbo_stream_from \"articles\" %>\n",
            "<%= turbo_stream_from \"articles\" %>\n<p id=\"img\"><%= avatar(32) %></p>\n<p id=\"link\"><%= linked_avatar(@articles.first) %></p>\n<p id=\"time\"><%= stamp(\"now\") %></p>\n<p id=\"tlink\"><%= stamp_link(\"then\") %></p>\n<p id=\"plain\"><%= plain_link %></p>\n<p id=\"titled\"><%= titled_link(@articles.first) %></p>\n<p id=\"labeled\"><%= labeled_link %></p>\n<p id=\"wrapped-plain\"><%= wrapped_plain %></p>\n<p id=\"mailed\"><%= mailed_link %></p>\n<p id=\"picked\"><%= picked_link %></p>\n<p id=\"replaced\"><%= replaced_link %></p>\n<p id=\"mixed\"><%= mixed_link %></p>\n<p id=\"captioned\"><%= captioned_link %></p>\n<p id=\"yielded\"><%= yield_linked(\"<z>\") %></p>\n",
        )
        .write(
            "test/controllers/helper_tags_controller_test.rb",
            r#"require "test_helper"

class HelperTagsControllerTest < ActionDispatch::IntegrationTest
  test "a helper's tag is markup" do
    Article.all.each { |a| a.update!(title: "<i>first</i>") }
    get articles_url
    assert_response :success
    assert_select "p#img img.avatar", 1
    assert_select "p#link a img.avatar", 1
    assert_select "p#time time", "now"
    assert_match %r{<p id="link"><a [^>]*href="/articles/\d+"[^>]*><img [^>]*class="avatar"[^>]*></a></p>}, response.body
    assert_includes response.body, %(<p id="tlink"><a href="/x"><time datetime="2026-01-01">then</time></a></p>)
    assert_includes response.body, %(<p id="plain"><a href="/y">&lt;b&gt;x&lt;/b&gt;</a></p>)
    assert_includes response.body, %(<p id="titled"><a href="/t">&lt;i&gt;first&lt;/i&gt;</a></p>)
    assert_includes response.body, %(<p id="labeled"><a href="/l">&lt;u&gt;l&lt;/u&gt;</a></p>)
    assert_includes response.body, %(<p id="wrapped-plain"><a href="/wp">&lt;b&gt;y&lt;/b&gt;</a></p>)
    assert_includes response.body, %(<p id="mailed"><a href="/mm">&lt;m&gt;</a></p>)
    assert_includes response.body, %(<p id="picked"><a href="/pk">&lt;p&gt;</a></p>)
    assert_includes response.body, %(<p id="replaced"><a href="/rp">&lt;r&gt;</a></p>)
    assert_includes response.body, %(<p id="mixed"><a href="/mx">&lt;x&gt;</a></p>)
    assert_includes response.body, %(<p id="captioned"><a href="/cp">&lt;c&gt;</a></p>)
    assert_includes response.body, %(<p id="yielded"><a href="/yb">&lt;z&gt;</a></p>)
  end
end
"#,
        )
}
