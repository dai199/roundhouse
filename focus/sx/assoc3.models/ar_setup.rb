class ArSetup
  def self.run
    [ArLink, ArLabel, ArNote, ArLine, ArLog].each { |m| m.delete_all }
    ArPost.delete_all
    post = ArPost.create!(id: 1, name: "P")
    ArPost.create!(id: 2, name: "Q")
    ArLabel.create!(id: 1, name: "a")
    ArLabel.create!(id: 2, name: "b")
    ArLink.create!(ar_post_id: 1, ar_label_id: 1)
    ArNote.create!(id: 1, ar_post_id: 1, name: "n1")
    ArNote.create!(id: 2, ar_post_id: 1, name: "n2")
    ArLine.create!(id: 1, ar_post_id: 1, name: "l1")
    ArLine.create!(id: 2, ar_post_id: 1, name: "l2")
    ArLog.create!(id: 1, subject: post, name: "g1")
    true
  end
end
