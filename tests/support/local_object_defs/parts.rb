class Parts
  def self.of(given)
    key = "outer"
    left = given.dup

    def left.take!(name)
      key = (1..3).map { |i| delete("#{name}(#{i}i)") }
      return "none" unless key.any?
      key.map(&:to_i).join("-")
    end

    def left.both = [take!("a"), self.take!("b")]

    taken = left.both
    [taken, left.take!("a"), left.size, key, given.size].inspect
  end
end
