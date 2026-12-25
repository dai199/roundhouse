class Shelf < ApplicationRecord
  has_closure_tree parent_column_name: "above_id", dependent: :destroy
  # `<<` gives a record the key alone, and nothing of the scope.
  has_many :books, -> { where(kind: "new").order(:title) }
  has_many :sorted_books, -> { order(:title) }, class_name: "Book"

  def self.filled
    shelf = create!(label: "books")
    shelf.books << Book.new(title: "b", kind: "old")
    shelf.sorted_books << [Book.new(title: "a"), Book.new(title: "c", kind: "new")]
    held = new(label: "held")
    held.sorted_books << Book.new(title: "z")
    held.save!
    found = find(shelf.id)
    [found.books.map(&:title), found.sorted_books.map { |book| [book.title, book.kind] }, find(held.id).sorted_books.map(&:title)].to_s
  end

  def self.asked
    top = create!(label: "top")
    mid = create!(label: "mid", parent: top)
    low = create!(label: "low", parent: mid)
    before = [low.depth, low.above_id == mid.id, low.root.label, mid.leaf?, ShelfHierarchy.count]
    mid.destroy
    [before, ShelfHierarchy.count, pluck(:label)].to_s
  end
end
