# What both converters use: the walk of a parsed test, and edits of its source.
require "prism"
class Skip < StandardError; end
def walk(n, &b) = (b.(n); n.compact_child_nodes.each { |c| walk(c, &b) })

# Source edits by byte offset, applied last to first.
class Edit
  def initialize(src) = (@src = src.b; @edits = [])
  def put(loc, text) = @edits << [loc.start_offset, loc.end_offset, text.b]
  def cut(from, to)
    s = +""; at = from
    @edits.select { |a, b, _| a >= from && b <= to && !(top_of?(a, b, from, to)) }.sort_by { |a, b, _| [a, -b] }.each { |a, b, t| next if a < at; s << @src.byteslice(at, a - at) << t; at = b }
    (s << @src.byteslice(at, to - at)).force_encoding("UTF-8")
  end
  # An edit of exactly the node asked for is that node's own place, not a change inside it.
  def top_of?(a, b, from, to) = a == from && b == to && @whole
  def inside(node)
    @whole = true
    text(node)
  ensure
    @whole = false
  end
  def body(node)
    return text(node) unless node.is_a?(Prism::BeginNode) && node.begin_keyword_loc.nil?
    from = node.statements&.location&.start_offset || node.location.start_offset
    last = node.ensure_clause || node.rescue_clause || node.statements
    to = last.is_a?(Prism::StatementsNode) ? last.location.end_offset : node.location.end_offset
    "begin\n#{cut(from, to)}"
  end
  def text(node) = cut(node.location.start_offset, node.location.end_offset)
end

