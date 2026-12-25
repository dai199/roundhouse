class Item < ApplicationRecord
  def self.bound(on) = on ? 2 : nil
  def self.ranks(rows) = rows.order(:id).pluck(:rank)

  def self.above(on) = ranks(where(rank: bound(on)..5))
  def self.below(on) = ranks(where(rank: 2..bound(on)))
  def self.within(on) = ranks(where(rank: bound(on)...bound(on)))
  def self.or_none(on) = ranks(where(rank: [nil, bound(on)..3]))
  def self.held(on)
    low = bound(on)
    ranks(where(name: "a", rank: low..))
  end
  def self.since(name) = ranks(where(at: find_by(name: name)&.at..Time.utc(2025, 1, 25)))
  def self.named(text) = where(name: text.presence..).order(:id).pluck(:name)
  def self.neither(on) = where.not(rank: bound(on)..3).order(:id).pluck(:rank)
  def self.after_all(rows, low) = ranks(rows.where(rank: low..3))

  def self.asked
    { "a" => 1, "b" => 2, "c" => 3, "d" => 7, "e" => nil }.each_with_index do |(name, rank), i|
      create!(name: name, rank: rank, at: Time.utc(2025, 1, 1 + i * 7))
    end
    create!(name: "a", rank: 4)
    [true, false].map { |on| [above(on), below(on), within(on), or_none(on), held(on)].to_s } +
      [[named("c?"), named(""), neither(true), neither(false)].to_s] +
      [[since("b"), since("nobody")].to_s, [after_all(all, 2), after_all(all, nil), after_all(where(name: "a"), nil)].to_s]
  end
end
