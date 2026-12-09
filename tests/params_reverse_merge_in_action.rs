//! `<permit-chain>.reverse_merge(defaults)` anywhere in an action, not
//! only as a params helper's return value.
//!
//! Ingest spells `hash.reverse_merge(defaults)` as
//! `defaults.merge(hash)`. The params lowering recognized that spelling
//! only at a method body's tail; anywhere else the permit chain inside
//! it was rewritten to the typed `WidgetParams` on its own, leaving
//! `{ price: 7 }.merge(WidgetParams.from_raw(...))`: a `TypeError` at
//! request time where Rails answers the permitted attributes with the
//! defaults filling the keys the request left out.

#[path = "support/emit_and_run.rs"]
mod emit_and_run;

const SCHEMA: &str = r#"ActiveRecord::Schema[8.1].define(version: 1) do
  create_table "widgets", force: :cascade do |t|
    t.string "name"
    t.integer "price", default: 0
    t.integer "role", default: 0, null: false
  end
end
"#;

fn app(controller: &str) -> emit_and_run::Overlay {
    emit_and_run::empty_app()
        .write("db/schema.rb", SCHEMA)
        .write("app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  primary_abstract_class\nend\n")
        .write("app/models/widget.rb", "class Widget < ApplicationRecord\n  enum :role, %i[member admin owner]\nend\n")
        .write("app/controllers/application_controller.rb", "class ApplicationController < ActionController::API\nend\n")
        .write("app/controllers/widgets_controller.rb", controller)
        .write(
            "config/routes.rb",
            "Rails.application.routes.draw do\n  resources :widgets, only: %i[create]\nend\n",
        )
}

const PROBE: &str = r##"
def post(body)
  env = { "REQUEST_METHOD" => "POST", "PATH_INFO" => "/widgets", "QUERY_STRING" => "", "CONTENT_TYPE" => "application/json", "CONTENT_LENGTH" => body.bytesize.to_s, "rack.input" => StringIO.new(body) }
  status, _headers, out = Main.run_rack(env)
  text = +""
  out.each { |part| text << part }
  [status, text]
end
got = [post(%({"widget":{"name":"delta"}})), post(%({"widget":{"name":"eps","price":"4"}}))]
want = [[200, %({"name":"delta","price":7,"role":"owner"})], [200, %({"name":"eps","price":4,"role":"owner"})]]
raise got.inspect unless got == want
puts "ALL OK"
"##;

#[test]
fn reverse_merge_assigned_in_an_action_fills_the_missing_keys() {
    app(r#"class WidgetsController < ApplicationController
  def create
    attrs = params.require(:widget).permit(:name, :price).reverse_merge(price: 7, role: :owner)
    widget = Widget.create!(attrs)
    render json: { name: widget.name, price: widget.price, role: widget.role }
  end
end
"#)
    .run_ruby(PROBE)
    .assert_passes();
}

#[test]
fn reverse_merge_passed_straight_to_create() {
    app(r#"class WidgetsController < ApplicationController
  def create
    widget = Widget.create!(params.require(:widget).permit(:name, :price).reverse_merge({ price: 7, role: :owner }))
    render json: { name: widget.name, price: widget.price, role: widget.role }
  end
end
"#)
    .run_ruby(PROBE)
    .assert_passes();
}

/// The defaults bound to a local first, then handed to `reverse_merge`
/// from a params helper: the same answer as the written-out Hash (#2182).
#[test]
fn reverse_merge_of_a_defaults_local_in_a_params_helper() {
    app(r#"class WidgetsController < ApplicationController
  def create
    widget = Widget.create!(widget_params)
    render json: { name: widget.name, price: widget.price, role: widget.role }
  end

  private

  def widget_params
    defaults = { price: 7, role: :owner }
    params.require(:widget).permit(:name, :price).reverse_merge(defaults)
  end
end
"#)
    .run_ruby(PROBE)
    .assert_passes();
}

/// The same with the local in the action, whose value is computed
/// (#2182).
#[test]
fn reverse_merge_of_a_defaults_local_in_an_action() {
    app(r#"class WidgetsController < ApplicationController
  def create
    defaults = { price: 3 + 4, role: :owner }
    attrs = params.require(:widget).permit(:name, :price).reverse_merge(defaults)
    widget = Widget.create!(attrs)
    render json: { name: widget.name, price: widget.price, role: widget.role }
  end
end
"#)
    .run_ruby(PROBE)
    .assert_passes();
}

/// A defaults local read again after the merge stays a local: only a
/// local the merge alone reads is folded into it, so the emit keeps
/// `defaults.merge` as before.
#[test]
fn a_defaults_local_read_twice_is_not_folded() {
    let (emitted, errors) = app(r#"class WidgetsController < ApplicationController
  def create
    defaults = { price: 7, role: :owner }
    attrs = params.require(:widget).permit(:name, :price).reverse_merge(defaults)
    widget = Widget.create!(attrs)
    render json: { name: widget.name, keys: defaults.keys }
  end
end
"#)
    .emit(roundhouse::project::BuildTarget::Ruby);
    let _ = errors;
    let controller = std::fs::read_to_string(emitted.join("app/controllers/widgets_controller.rb")).unwrap();
    assert!(controller.contains("defaults = { price: 7, role: :owner }"), "{controller}");
    assert!(controller.contains("defaults.merge("), "{controller}");
}

/// The action's emit, from an app whose `create` is `body`.
fn emitted_create(body: &str) -> String {
    let (emitted, _errors) = app(&format!("class WidgetsController < ApplicationController\n  def create\n{body}  end\nend\n"))
        .emit(roundhouse::project::BuildTarget::Ruby);
    std::fs::read_to_string(emitted.join("app/controllers/widgets_controller.rb")).unwrap()
}

/// Shapes where moving the Hash into the merge would change what Ruby
/// answers keep the local, as main does: a `defined?` that reads it, a
/// merge in a branch (its default would no longer be evaluated when the
/// branch is not taken), the merge's statement assigning the local
/// first, and a merge of a plain Hash rather than a permit chain.
#[test]
fn a_defaults_local_the_fold_would_change_stays_a_local() {
    for body in [
        "    defaults = { price: 7 }\n    attrs = params.require(:widget).permit(:name, :price).reverse_merge(defaults)\n    render json: { d: defined?(defaults) }\n",
        "    defaults = { price: 7 }\n    attrs = params[:widget] && params.require(:widget).permit(:name, :price).reverse_merge(defaults)\n    render json: { a: attrs.nil? }\n",
        "    defaults = { price: 7 }\n    pair = [defaults = { price: 8 }, params.require(:widget).permit(:name, :price).reverse_merge(defaults)]\n    render json: { n: pair.size }\n",
        "    defaults = { price: 7 }\n    attrs = {}.reverse_merge(defaults)\n    render json: attrs\n",
    ] {
        let controller = emitted_create(body);
        assert!(controller.contains("defaults = { price: 7 }"), "{body}\n{controller}");
    }
}

/// A default that reads a variable keeps the value it had where the
/// source builds the Hash, though an earlier argument of the call
/// holding the merge changes the variable (#2445 review): the default is
/// read into a fresh local before that argument runs.
#[test]
fn a_folded_default_is_evaluated_where_the_source_builds_it() {
    let controller = emitted_create(
        "    price = 7\n    defaults = { price: price, role: :owner }\n    attrs = Array(price = 8).push(params.require(:widget).permit(:name, :price).reverse_merge(defaults))\n    render json: { n: attrs.size }\n",
    );
    let hoist = controller.find("__defaults_price = price").unwrap_or_else(|| panic!("{controller}"));
    let later = controller.find("price = 8").unwrap_or_else(|| panic!("{controller}"));
    assert!(hoist < later, "{controller}");
}

/// Whether the `price` setter's value comes from the hoisted `local`:
/// read directly, or through the copy the params lowering makes before
/// its guard (#2459), copied before the setter runs and not written in
/// between.
fn reads_default(controller: &str, local: &str) -> bool {
    if controller.contains(&format!("_p.price = {local}\n")) {
        return true;
    }
    let copy = format!("_p_default_price = {local}\n");
    let (Some(at), Some(set)) = (controller.find(&copy), controller.find("_p.price = _p_default_price\n")) else {
        return false;
    };
    at < set && !controller[at + copy.len()..set].contains("_p_default_price =")
}

/// A computed default is evaluated once, before the merge, whether or
/// not the request provides its key: it goes into a fresh local at the
/// Hash's place, and the folded Hash reads that local. A literal stays
/// in place.
#[test]
fn a_computed_default_is_hoisted_before_the_merge() {
    let controller = emitted_create(
        "    defaults = { price: Widget.count + 7, role: :owner }\n    attrs = params.require(:widget).permit(:name, :price).reverse_merge(defaults)\n    render json: attrs\n",
    );
    let hoist = controller.find("__defaults_price = ").unwrap_or_else(|| panic!("{controller}"));
    let merge = controller.find("from_raw").unwrap_or_else(|| panic!("{controller}"));
    assert!(hoist < merge, "{controller}");
    // The params lowering may copy the local again before its guard
    // (#2459); either way the setter's value comes from it.
    assert!(reads_default(&controller, "__defaults_price"), "{controller}");
    assert!(!controller.contains("__defaults_role"), "{controller}");
}

/// The hoisted local's name is one the method does not use: a user local
/// spelled like it keeps its own value and the default keeps its own
/// (#2445 review).
#[test]
fn a_hoisted_default_takes_a_name_the_method_does_not_use() {
    let controller = emitted_create(
        "    defaults = { price: Widget.count + 7, role: :owner }\n    attrs = Array(__defaults_price = 8).push(params.require(:widget).permit(:name, :price).reverse_merge(defaults))\n    render json: { n: attrs.size }\n",
    );
    assert!(controller.contains("__defaults_price_2 = "), "{controller}");
    assert!(reads_default(&controller, "__defaults_price_2"), "{controller}");
}

/// Nor is it the name of a helper the method calls bare: after
/// `__defaults_price = …`, a bare `__defaults_price` would read the local
/// (#2445 review).
#[test]
fn a_hoisted_default_does_not_take_a_bare_helpers_name() {
    let (emitted, _errors) = app("class WidgetsController < ApplicationController\n  def create\n    defaults = { price: Widget.count + 7, role: :owner }\n    attrs = params.require(:widget).permit(:name, :price).reverse_merge(defaults)\n    render json: { n: __defaults_price }\n  end\n\n  private\n\n  def __defaults_price\n    1\n  end\nend\n")
        .emit(roundhouse::project::BuildTarget::Ruby);
    let controller = std::fs::read_to_string(emitted.join("app/controllers/widgets_controller.rb")).unwrap();
    assert!(controller.contains("__defaults_price_2 = "), "{controller}");
    assert!(!controller.contains("__defaults_price = "), "{controller}");
}
