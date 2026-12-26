//! A class-side ivar beside a class method of its name: inherited, a descendant's, or its own class's (#1266).

use super::emit_and_run::{self, Overlay};

const TONE: &str = "class Tone
  def self.label = \"p\"

  def self.size
    3
  end

  def self.items
    @items ||= [\"x\"]
  end

  def self.label_2 = \"q\"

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

  def self.items
    [\"y\"]
  end

  def self.apart
    @class_label = \"one\"
    @label = \"two\"
    @label_2 = \"three\"
    \"#{@class_label}/#{@label}/#{@label_2}\"
  end

  def self.count
    @count ||= 1 + size
  end

  def self.memo
    @memo ||= \"m\"
  end
end
";

pub const CALLS: &[&str] = &["Hue.paint", "Hue.painted", "Hue.grow", "Hue.keep(\"kept\")", "Hue.shade", "Hue.count", "Hue.count", "Tone.label", "Tone.items.length", "Hue.apart"];

/// CRuby's answers to `CALLS`.
pub const ANSWERS: &str = "p c 3/8 kept none 4 4 p 1 one/two/three";

pub fn app() -> Overlay {
    emit_and_run::real_blog().write("app/models/tone.rb", TONE).write("app/models/hue.rb", HUE)
}
