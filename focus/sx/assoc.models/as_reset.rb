class AsReset
  def self.run
    [AsTagging, AsTag, AsBadge, AsPlayer, AsTeam, AsNode].each { |m| m.delete_all }
    t = AsTeam.create!(id: 1, name: "Red")
    AsTeam.create!(id: 2, name: "Blue")
    AsPlayer.create!(id: 1, as_team_id: 1, name: "Al", rank: 2)
    AsPlayer.create!(id: 2, as_team_id: 1, name: "Bo", rank: 1)
    AsPlayer.create!(id: 3, name: "Cy", rank: 3)
    AsBadge.create!(id: 1, as_player_id: 1, code: "x")
    AsTag.create!(id: 1, label: "hot")
    AsTag.create!(id: 2, label: "cold")
    AsTagging.create!(id: 1, as_tag_id: 1, taggable: t)
    AsNode.create!(id: 1, name: "root")
    AsNode.create!(id: 2, name: "kid", parent_id: 1)
    AsNode.create!(id: 3, name: "grandkid", parent_id: 2)
    true
  end
end
