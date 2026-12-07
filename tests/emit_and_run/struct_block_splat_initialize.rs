//! Two `X = Struct.new(…) do … end` constants whose block's defs were left
//! at expression position, each a `nested def` raise the class body ran as
//! it loaded: members splatted from a sibling constant (`Struct.new(*KEYS)`),
//! and a block that defines `initialize` over the generated one, which its
//! `super` reaches.

use super::emit_and_run;

const GADGET: &str = r#"class Gadget
  PARTS = %i[left right].freeze

  Pair = Struct.new(*PARTS) do
    attr_accessor :label

    def span
      right - left
    end
  end
end
"#;

const WIDGET: &str = r##"module Widget
  Settings = Struct.new(:size, :color, keyword_init: true) do
    def initialize(size: 1, color: "red")
      super
    end

    def describe
      "#{size} #{color}"
    end
  end

  Point = Struct.new(:x, :y) do
    def initialize(x, y = x * 2)
      super(x, y)
    end
  end
end
"##;

const SCRIPT: &str = r#"pair = Gadget::Pair.new(2, 7)
pair.label = "p"
given = Widget::Settings.new(color: "blue")
point = Widget::Point.new(3)
got = [pair.span, pair.label, Gadget::PARTS, given.describe, Widget::Settings.new.describe, point.x, point.y]
want = [5, "p", [:left, :right], "1 blue", "1 red", 3, 6]
raise got.inspect unless got == want
puts "struct block splat and initialize passed"
"#;

fn app() -> emit_and_run::Overlay {
    emit_and_run::real_blog().write("app/models/gadget.rb", GADGET).write("app/models/widget.rb", WIDGET)
}

#[test]
fn a_struct_block_over_splatted_members_or_its_own_initialize_keeps_its_defs() {
    let errors = app().check_errors();
    assert!(errors.is_empty(), "{errors:#?}");
    let run = app().run_ruby(SCRIPT);
    run.assert_passes();
    assert!(run.stdout.contains("struct block splat and initialize passed"), "{}", run.stdout);
}
