//! An app whose CSP generates a nonce per request (lobsters: `script-src :self` and a nonce generator) writes that
//! nonce on the importmap's tags, as importmap-rails passes `request.content_security_policy_nonce`: built once at load,
//! the tags would carry none and the browser would block the importmap. Shared by `emit_and_run::importmap_nonce`
//! (ruby) and `spinel_toolchain::importmap_nonce` (the Spinel lane).

use super::emit_and_run;

pub const TEST: &str = "test/controllers/importmap_nonces_controller_test.rb";

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog()
        .write(
            "config/initializers/content_security_policy.rb",
            "Rails.application.configure do\n  config.content_security_policy do |policy|\n    policy.default_src :none\n    policy.script_src :self\n  end\n  config.content_security_policy_nonce_generator = ->(request) { SecureRandom.base64(16) }\n  config.content_security_policy_nonce_directives = %w[script-src]\nend\n",
        )
        .write(
            TEST,
            r##"require "test_helper"

class ImportmapNoncesControllerTest < ActionDispatch::IntegrationTest
  test "the importmap carries the request's nonce" do
    nonces = []
    2.times do
      get articles_url
      assert_response :success
      meta = response.body[/<meta name="csp-nonce" content="([^"]+)"/, 1]
      raise "no csp-nonce meta" if meta.nil?
      assert_includes response.body, %(<script type="importmap" data-turbo-track="reload" nonce="#{meta}">)
      assert_includes response.body, %(<script type="module" nonce="#{meta}">import "application"</script>)
      nonces << meta
    end
    raise "the nonce did not change between requests" if nonces.uniq.length != 2
  end
end
"##,
        )
}
