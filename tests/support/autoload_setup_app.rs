//! An app whose initializer configures Rails' autoloaders (#2643): empty
//! namespace modules, a directory pushed under each in a loop, and an
//! ignored directory. The answers are Rails 8.1.4's, with eager loading.

use super::emit_and_run::{self, Overlay};

pub const INITIALIZER: &str = r##"Rails.autoloaders.main.ignore(Rails.root.join("lib", "rubocop"))

module Billing; end
module Reports; end

[Billing, Reports].each do |constant|
  Rails.autoloaders.main.push_dir(
    Rails.root.join("app", constant.name.underscore).to_s, namespace: constant
  )
end
"##;

const INVOICE: &str = "module Billing\n  class Invoice\n    RATE = 3\n\n    def total(count)\n      count * RATE + Tax::Rate.new.percent\n    end\n  end\nend\n";
const RATE: &str = "class Billing::Tax::Rate\n  def percent\n    7\n  end\nend\n";
const DAILY: &str = "module Reports\n  class Daily\n    def self.title\n      \"daily\"\n    end\n  end\nend\n";

/// [`INITIALIZER`]'s app with `initializer` in its place.
pub fn app(initializer: &str) -> Overlay {
    emit_and_run::real_blog()
        .write("config/initializers/autoloading.rb", initializer)
        .write("app/billing/invoice.rb", INVOICE)
        .write("app/billing/tax/rate.rb", RATE)
        .write("app/reports/daily.rb", DAILY)
        .write("lib/rubocop/cop.rb", "class RubocopCop < RuboCop::Cop::Base\n  def on_send(node)\n    add_offense(node)\n  end\nend\n")
        .write(
            "app/models/billing_summary.rb",
            "class BillingSummary\n  def self.show\n    [Billing::Invoice.new.total(2).to_s, Reports::Daily.title, Billing.name, Billing::Tax.name].join(\" \")\n  end\nend\n",
        )
}

pub const ASSERTIONS: &str = r##"got = BillingSummary.show
raise "autoload #{got.inspect}" unless got == "13 daily Billing Billing::Tax"
puts "autoload passed"
"##;
