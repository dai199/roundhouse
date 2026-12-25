module Syncs
  extend ActiveSupport::Concern

  included do
    def sync_action
      if id_previously_changed?
        "CREATE"
      elsif updated_at_previously_changed?
        if respond_to?(:inactive?) && status_previous_change == ["active", "inactive"]
          "DELETE"
        else
          "UPDATE"
        end
      end
    end
  end

  def sync_state = respond_to?(:inactive?) ? status : "none"

  def sync_note
    return "asleep" if self.respond_to?(:inactive?) && inactive?
    unless respond_to?(:rank_of)
      return "unranked"
    end
    rank_of("sync")
  end
end
