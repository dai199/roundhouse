//! A class-side ivar beside a class method of its name: inherited, a descendant's, or its own class's (#1266).

use super::emit_and_run::{self, Overlay};

const TONE: &str = "class Tone
  def self.label = \"p\"

  def self.size
    3
  end

  def self.keep(value)
    @shade = value
    @shade
  end
end
";

const HUE: &str = "class Hue < Tone
  def self.paint
    @label = \"c\"
    label
  end

  def self.painted
    @label
  end

  def self.grow
    @size ||= 7
    @size += 1
    \"#{size}/#{@size}\"
  end

  def self.shade
    \"none\"
  end

  def self.count
    @count ||= 1 + size
  end

  def self.memo
    @memo ||= \"m\"
  end
end
";

pub const CALLS: &[&str] = &["Hue.paint", "Hue.painted", "Hue.grow", "Hue.keep(\"kept\")", "Hue.shade", "Hue.count", "Hue.count", "Tone.label"];

/// CRuby's answers to `CALLS`.
pub const ANSWERS: &str = "p c 3/8 kept none 4 4 p";

pub fn app() -> Overlay {
    emit_and_run::real_blog().write("app/models/tone.rb", TONE).write("app/models/hue.rb", HUE)
}
