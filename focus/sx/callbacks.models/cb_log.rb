class CbLog
  LINES = []

  def self.add(line)
    LINES << line
  end

  def self.run
    LINES.clear
    yield LINES
    out = LINES.map { |l| l }
    CbNote.delete_all
    CbPost.delete_all
    LINES.clear
    out
  end
end
