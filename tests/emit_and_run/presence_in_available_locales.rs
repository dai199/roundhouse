//! `value.presence_in(I18n.config.available_locales_set)`, the allow-list
//! check a request's or a recipient's locale passes through. The gem's set
//! holds each available locale as a String and as a Symbol, so either
//! spelling answers itself and anything else nil; the pair is
//! `I18n.available_presence`, whatever the value's type. Expectations from
//! activesupport 8.1.4.1 with i18n 1.15.2 and `available_locales = [:en, :ja]`.
//! The Set alone has no runtime, so any other read of it is still refused.

use super::emit_and_run;

const PICKER: &str = r#"class LocalePicker
  def self.pick(value)
    value.presence_in(I18n.config.available_locales_set)
  end

  def self.pick_text(value)
    value.to_s.presence_in(I18n.config.available_locales_set)
  end

  def self.or_default(value)
    value.presence_in(I18n.config.available_locales_set) || I18n.default_locale
  end

  def self.for_record(record)
    record.try(:title).presence_in(I18n.config.available_locales_set) || I18n.default_locale
  end
end
"#;

/// A request's locale, typed a String by `params`, as a controller permits it.
const CONTROLLER: &str = r#"class LocalesController < ApplicationController
  def index
    render plain: allowed_locale(params[:locale]).inspect
  end

  private

  def allowed_locale(requested)
    requested.presence_in(I18n.config.available_locales_set)
  end
end
"#;

const ASSERTIONS: &str = r#"values = ["en", :en, "ja", :ja, "de", :de, nil, "", "EN", 1]
got = values.map { |v| LocalePicker.pick(v) }
raise "pick: #{got.inspect}" unless got == ["en", :en, "ja", :ja, nil, nil, nil, nil, nil, nil]
got = values.map { |v| LocalePicker.pick_text(v) }
raise "pick_text: #{got.inspect}" unless got == ["en", "en", "ja", "ja", nil, nil, nil, nil, nil, nil]
got = values.map { |v| LocalePicker.or_default(v) }
raise "or_default: #{got.inspect}" unless got == ["en", :en, "ja", :ja, :en, :en, :en, :en, :en, :en]
got = [LocalePicker.for_record(Article.new(title: "ja")), LocalePicker.for_record(Article.new(title: "fr")), LocalePicker.for_record(nil)]
raise "for_record: #{got.inspect}" unless got == ["ja", :en, :en]
got = ["locale=ja", "locale=de", "locale=JA", ""].map do |query|
  response = Main.run_rack("REQUEST_METHOD" => "GET", "PATH_INFO" => "/locales", "QUERY_STRING" => query, "rack.input" => StringIO.new(""))
  raise "GET /locales?#{query} answered #{response[0]}" unless response[0] == 200
  text = +""
  response[2].each { |part| text << part }
  text
end
raise "controller: #{got.inspect}" unless got == ["\"ja\"", "nil", "nil", "nil"]
puts "available locales presence passed"
"#;

fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write("config/locales/ja.yml", "ja:\n  hello: \"konnichiwa\"\n")
        .write("app/models/locale_picker.rb", PICKER)
        .edit("config/routes.rb", "  root \"articles#index\"\n", "  root \"articles#index\"\n  get \"/locales\", to: \"locales#index\"\n")
        .write("app/controllers/locales_controller.rb", CONTROLLER)
}

/// The Spinel emit, short of its toolchain: `I18n.available_presence` reports no error there either.
#[test]
fn the_spinel_emit_takes_the_available_locales_check() {
    let (_tree, errors) = app().emit(roundhouse::project::BuildTarget::Spinel);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn a_value_present_in_the_available_locales_set_is_itself() {
    let run = app().run_ruby(ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("available locales presence passed"), "{}", run.stdout);
}

#[test]
#[ignore = "requires the Spinel toolchain"]
fn a_value_present_in_the_available_locales_set_is_itself_on_spinel() {
    let run = app().run_spinel(ASSERTIONS);
    run.assert_passes();
    assert!(run.stdout.contains("available locales presence passed"), "{}", run.stdout);
}

/// Only `presence_in` reads the Set as a whole; `include?` on it has no runtime to call.
#[test]
fn the_available_locales_set_read_alone_is_still_refused() {
    let errors = emit_and_run::real_blog()
        .edit("config/routes.rb", "  root \"articles#index\"\n", "  root \"articles#index\"\n  get \"/locales\", to: \"locales#index\"\n")
        .write(
            "app/controllers/locales_controller.rb",
            "class LocalesController < ApplicationController\n  def index\n    render plain: I18n.config.available_locales_set.include?(params[:locale]).to_s\n  end\nend\n",
        )
        .check_errors();
    assert!(errors.iter().any(|e| e.contains("no known method `available_locales_set`")), "{errors:?}");
}
