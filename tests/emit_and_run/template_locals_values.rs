use super::template_locals_values_contract as shared;

#[test]
fn a_template_local_holds_a_render_and_takes_its_declared_default() {
    let run = shared::app().run_ruby(&format!("Db.configure(\":memory:\")\nSchema.statements.each {{ |sql| Db.exec(sql) }}\n{}", shared::SCRIPT));
    run.assert_passes();
    assert!(run.stdout.contains("template locals: passed"), "{}", run.stdout);
}

/// `opts = { locals: … }; render :show, **opts` ran the view with nil for each local and dropped the Hash's.
#[test]
fn locals_inside_a_forwarded_hash_raise() {
    let run = super::emit_and_run::real_blog()
        .edit("config/routes.rb", "  resources :articles do", "  get \"hidden\", to: \"pages#hidden\"\n  resources :articles do")
        .write(
            "app/controllers/pages_controller.rb",
            "class PagesController < ApplicationController\n  def hidden\n    opts = { locals: { slug: \"secret\" } }\n    render :show, layout: false, **opts\n  end\n\n  def shown\n    render :show, layout: false, locals: { slug: \"x\" }\n  end\nend\n",
        )
        .write("app/views/pages/show.html.erb", "[<%= slug %>]")
        .run_ruby(
            r##"c = PagesController.new
c.params = {}
message = begin
  c.process_action(:hidden)
  "answered #{c.body.inspect}"
rescue ArgumentError => e
  e.message
end
raise message unless message.start_with?("locals: inside a forwarded Hash")
"##,
        );
    run.assert_passes();
}
