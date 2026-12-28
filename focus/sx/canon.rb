# canon(line) : attributes in one order, `<br />` as `<br>`, and neither a hidden field's autocomplete nor an empty token
def canon(l)
  return l if l.nil? || l.start_with?("!")
  l = l.gsub(%r{<input type="hidden" name="authenticity_token" value=""[^>]*>}, "")
  l.gsub(/<([a-z][\w-]*)((?:\s+[\w:-]+(?:="[^"]*")?)*)\s*\/?>/) { "<#{$1}#{$2.scan(/[\w:-]+(?:="[^"]*")?/).reject { |a| a == 'autocomplete="off"' }.sort.map { |a| " " + a }.join}>" }
end
