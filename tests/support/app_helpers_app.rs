//! #1681: `app/helpers` methods called bare from a template and a layout.
//! Strict targets emitted no helper module and kept the call bare. Each line
//! of `VIEW` is tagged `<p id="…">`, and `RENDERS` is what Rails 8.1.4
//! renders for it.

use super::{content_tag_options, emit_and_run};

pub const HELPER: &str = r##"module GreetingHelper
  def greeting(name)
    "Hello, #{name}"
  end

  def quoted(text, mark = "'")
    "#{mark}#{text}#{mark}"
  end

  def labeled(text, prefix: "<", suffix: ">")
    "#{prefix}#{text}#{suffix}"
  end

  def required(text:, mark:)
    "#{text}#{mark}"
  end

  def titled(name)
    greeting(name) + "!"
  end

  def badge(text)
    content_tag(:span, text, class: "badge")
  end

  def marked(text)
    "<b>#{text}</b>".html_safe
  end

  def rawed(text)
    raw("<i>#{text}</i>")
  end

  def escaped(text)
    h(text)
  end

  def home_link(label)
    link_to label, articles_path
  end

  def sized(count)
    return "none" if count == 0
    count > 1 ? "many" : "one"
  end

  def active?(name)
    name == "x"
  end

  def maybe(flag)
    flag ? "yes & no" : nil
  end

  def either(flag)
    flag ? link_to("a", "/x") : "a & b"
  end

  def assembled(name)
    out = content_tag(:b, name)
    out + "<"
  end

  def row(label)
    "row #{label}"
  end
end
"##;

pub const NESTED: &str = "module Admin::IconHelper\n  def icon(name)\n    tag.i(name, class: \"icon\")\n  end\nend\n";

pub const VIEW: &str = r##"<p id="a"><%= greeting("<b>") %></p>
<p id="b"><%= quoted("q") %><%= quoted("q", "&") %></p>
<p id="c"><%= labeled("k", suffix: "]") %><%= labeled("k") %></p>
<p id="d"><%= required(mark: "&", text: "r") %></p>
<p id="e"><%= titled("<t>") %></p>
<p id="f"><%= badge("<u>") %></p>
<p id="g"><%= marked("m") %><%= rawed("<u>r</u>") %><%= escaped("<") %></p>
<p id="h"><%= home_link("<h>") %></p>
<p id="i"><%= sized(0) %><%= sized(1) %><%= sized(2) %></p>
<p id="j"><% if active?("x") %>on<% end %><%= active?("y") %></p>
<p id="k"><%= maybe(true) %><%= maybe(false) %></p>
<p id="l"><%= either(true) %><%= either(false) %></p>
<p id="m"><%= assembled("<") %></p>
<p id="n"><%= icon("<") %></p>
<p id="o"><%= link_to greeting("<l>"), articles_path %></p>
<p id="p"><%= content_tag(:i, badge("n")) %></p>
<p id="q"><%= "#{badge(1.to_s)}".length %></p>
<% ["1", "2"].each do |quoted| %><p id="r"><%= quoted %><%= quoted(quoted) %></p><% end %>
<%= render "row", row: "given" %>
"##;

pub const RENDERS: &[&str] = &[
    r#"<p id="a">Hello, &lt;b&gt;</p>"#,
    r#"<p id="b">&#39;q&#39;&amp;q&amp;</p>"#,
    r#"<p id="c">&lt;k]&lt;k&gt;</p>"#,
    r#"<p id="d">r&amp;</p>"#,
    r#"<p id="e">Hello, &lt;t&gt;!</p>"#,
    r#"<p id="f"><span class="badge">&lt;u&gt;</span></p>"#,
    r#"<p id="g"><b>m</b><i><u>r</u></i>&lt;</p>"#,
    r#"<p id="h"><a href="/articles">&lt;h&gt;</a></p>"#,
    r#"<p id="i">noneonemany</p>"#,
    r#"<p id="j">onfalse</p>"#,
    r#"<p id="k">yes &amp; no</p>"#,
    r#"<p id="l"><a href="/x">a</a>a &amp; b</p>"#,
    r#"<p id="m"><b>&lt;</b>&lt;</p>"#,
    r#"<p id="n"><i class="icon">&lt;</i></p>"#,
    r#"<p id="o"><a href="/articles">Hello, &lt;l&gt;</a></p>"#,
    r#"<p id="p"><i><span class="badge">n</span></i></p>"#,
    r#"<p id="q">28</p>"#,
    r#"<p id="r">1&#39;1&#39;</p>"#,
    r#"<p id="s">given</p>"#,
];

/// real-blog with `GET /probe` rendering `VIEW`, and the layout calling a helper too.
pub fn app() -> emit_and_run::Overlay {
    content_tag_options::app_rendering(VIEW, RENDERS)
        .write("app/helpers/greeting_helper.rb", HELPER)
        .write("app/helpers/admin/icon_helper.rb", NESTED)
        // A local a render passes is read ahead of the helper of its name.
        .write("app/views/probes/_row.html.erb", "<p id=\"s\"><%= row %></p>\n")
        .edit("app/views/layouts/application.html.erb", "  <body>\n", "  <body>\n    <p id=\"layout\"><%= greeting(\"layout\") %></p>\n")
}
