//! `include ActiveRecord::TokenFor` written on a model that declares `generates_token_for` (roundhouse#2642): Rails
//! includes the module in `ActiveRecord::Base`, so the line changes nothing.

use super::emit_and_run;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog().edit(
        "app/models/article.rb",
        "class Article < ApplicationRecord\n",
        "class Article < ApplicationRecord\n  include ActiveRecord::TokenFor\n  generates_token_for(:share, expires_in: 1.hour) { title }\n  generates_token_for :open\n",
    )
}

/// Minted by Rails 8.1.4 with `secret_key_base` "test-secret" for article 7, titled as `SCRIPT` titles it: `:share`
/// expiring in 2100, `:open`, and a `:share` that expired in 2020.
pub const SCRIPT: &str = r#"
Rails.secret_key_base = "test-secret"
share = "eyJfcmFpbHMiOnsiZGF0YSI6WzcsIkNhZsOpIFwicVwiIFx1MDAzY2JcdTAwM2UiXSwiZXhwIjoiMjEwMC0wMS0wMVQwMTowMDowMC4wMDBaIiwicHVyIjoiQXJ0aWNsZVxuc2hhcmVcbjM2MDAifX0=--aa77b8fc133fb9a9f247531f418364576249a08b"
open_token = "eyJfcmFpbHMiOnsiZGF0YSI6WzddLCJwdXIiOiJBcnRpY2xlXG5vcGVuXG4ifX0=--cebfa20301b271f51e647c24a7cbd55de014dbdd"
expired = "eyJfcmFpbHMiOnsiZGF0YSI6WzcsIkNhZsOpIFwicVwiIFx1MDAzY2JcdTAwM2UiXSwiZXhwIjoiMjAyMC0wMS0wMVQwMTowMDowMC4wMDBaIiwicHVyIjoiQXJ0aWNsZVxuc2hhcmVcbjM2MDAifX0=--4d2a79b8bdeca7c9d06ae073f6805715147ae57f"
title = "Caf\u00e9 \"q\" <b>"
article = Article.create!(id: 7, title: title, body: "a body long enough for the validation")
raise "open differs from rails: #{article.generate_token_for(:open)}" unless article.generate_token_for(:open) == open_token
raise "rails' share token rejected" unless Article.find_by_token_for(:share, share)&.id == 7
raise "rails' open token rejected" unless Article.find_by_token_for!(:open, open_token).id == 7
raise "own share token rejected" unless Article.find_by_token_for(:share, article.generate_token_for(:share))&.id == 7
raise "expired" unless Article.find_by_token_for(:share, expired).nil?
raise "another purpose" unless Article.find_by_token_for(:open, share).nil?
raise "tampered" unless Article.find_by_token_for(:share, share + "x").nil?
missing = [open_token, nil][1]
raise "no token" unless Article.find_by_token_for(:share, missing).nil?
article.update!(title: "Changed")
raise "a changed value" unless Article.find_by_token_for(:share, share).nil?
raise "a token without a value" unless Article.find_by_token_for(:open, open_token)&.id == 7
refused = 0
[expired, share].each do |token|
  begin
    Article.find_by_token_for!(:share, token)
  rescue ActiveSupport::MessageVerifier::InvalidSignature
    refused += 1
  end
end
raise "the bang form refused #{refused}" unless refused == 2
puts "PASS token_for"
"#;
