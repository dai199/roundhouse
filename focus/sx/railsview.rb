%w[activesupport activemodel activerecord actionview actionpack railties].each { |g| gem g, "8.1.4" }; require "rails"; require "active_record"; require "action_controller"; require "action_view"; require "sqlite3"
ActiveRecord::Base.establish_connection(adapter: "sqlite3", database: ":memory:"); ActiveRecord::Schema.verbose = false
ActiveRecord::Schema.define { create_table(:articles) { |t| t.string :title; t.text :body; t.timestamps }; create_table(:comments) { |t| t.references :article; t.string :commenter; t.text :body; t.timestamps } }
class ApplicationRecord < ActiveRecord::Base; self.abstract_class = true; end
class Article < ApplicationRecord; has_many :comments; validates :title, presence: true; validates :body, presence: true, length: { minimum: 10 }; end
class Comment < ApplicationRecord; belongs_to :article; end
ROUTES = ActionDispatch::Routing::RouteSet.new; ROUTES.draw { root "articles#index"; resources(:articles) { resources :comments, only: %i[create destroy] } }
class ArticlesController < ActionController::Base; include ROUTES.url_helpers; end
ActionView::Helpers::FormTagHelper.default_enforce_utf8 = false; ActionView::Helpers::FormHelper.form_with_generates_remote_forms = false
ActionView::Helpers::FormHelper.form_with_generates_ids = true; ActionView::Base.field_error_proc = proc { |html, _| %(<div class="field_with_errors">#{html}</div>).html_safe }
ActionView::Helpers::ButtonHelper rescue nil; ActionView::Helpers::UrlHelper.button_to_generates_button_tag = true; ActionView::Base.automatically_disable_submit_tag = true
AT = Time.utc(2026, 1, 2, 3, 4, 5); t = Article.create!(title: "A <b> & c", body: "Long enough a body", created_at: AT, updated_at: AT)
File.readlines(ARGV[0], chomp: true).each_with_index do |e, i|
  c = ArticlesController.new; c.request = ActionDispatch::TestRequest.create; c.request.host = "www.example.com"; v = c.view_context; v.instance_variable_set(:@article, t)
  def v.protect_against_forgery? = false
  puts "#{i}\t#{v.render(inline: e.include?("<%") ? e + "\n" : "<%= #{e} %>\n").to_str.gsub("\n", "\\n")}"
rescue Exception => x
  puts "#{i}\t!#{x.class} #{x.message[0, 110].gsub("\n", " ")}"
end
