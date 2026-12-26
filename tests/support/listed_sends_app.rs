//! A `send` of a name a constant list spells, on `self` and on another object. Shared by
//! `emit_and_run::listed_sends` (ruby) and `spinel_toolchain::listed_sends`.

use super::emit_and_run;

const BASE: &str = r##"class BasePanel
  NAMES = %w[left right].freeze
  SYMBOLS = [:left_x, :right_x].freeze

  def left_x = "L"
  def right_x = "R"

  def move_left(by)
    @left = by
  end

  def move_right(by)
    @right = by
  end

  def moved = "#{@left}/#{@right}"
end
"##;

const PANEL: &str = r##"class Panel < BasePanel
  SIDES = %w[left right].freeze
  WHOLE = %w[left_x right_x].freeze

  def on_self = SIDES.map { |k| send(:"#{k}_x") }
  def by_string = SIDES.map { |k| __send__("#{k}_x") }
  def inherited = NAMES.map { |k| send(:"#{k}_x") }
  def named = BasePanel::NAMES.map { |k| send(:"#{k}_x") }
  def symbols = SYMBOLS.map { |k| send(k) }
  def strings = WHOLE.map { |k| send(k) }
  def on_other(other) = SIDES.map { |k| other.public_send(:"#{k}_x") }

  def moves(other)
    count = 0
    SIDES.each { |k| other.send("move_#{k}", count += 1) }
    other.moved
  end

  def every?(other) = SIDES.all? { |k| other.send(:"#{k}_x") == "L" }
  def some?(other) = SIDES.any? { |k| other.send(:"#{k}_x") == "R" }
end
"##;

pub const SCRIPT: &str = r##"
panel = Panel.new
other = BasePanel.new
[panel.on_self, panel.by_string, panel.inherited, panel.named, panel.symbols, panel.strings, panel.on_other(other)].each_with_index do |got, i|
  raise "walk #{i}: #{got.inspect}" unless got == ["L", "R"]
end
raise "arguments: #{panel.moves(other)}" unless panel.moves(other) == "1/2"
raise "all?" if panel.every?(other)
raise "any?" unless panel.some?(other)
puts "listed sends passed"
"##;

pub fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog().write("app/lib/base_panel.rb", BASE).write("app/lib/panel.rb", PANEL)
}
