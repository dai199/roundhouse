# The ActiveJob half of tests/sidekiq_native/run_oracle.rb: jobs on
# `queue_adapter :sidekiq` that declare `sidekiq_retry_in` and
# `sidekiq_retries_exhausted`, which Sidekiq reads through the envelope's
# `wrapped` (`JobRetry#delay_for`, `#retries_exhausted`). Each is the
# worker of the same scenario in oracle_jobs.rb, as a job.
require_relative "oracle_jobs"
require "active_job"
require File.join(Gem.loaded_specs["sidekiq"].full_gem_path,
  "lib/active_job/queue_adapters/sidekiq_adapter")

ActiveJob::Base.logger = Logger.new(File::NULL)
ActiveJob::Base.queue_adapter = :sidekiq

class RetryInJob < ActiveJob::Base
  sidekiq_options retry: 2
  sidekiq_retry_in do |count|
    (count**4) + 15 + (count * 10)
  end
  def perform(id)
    RunNotes.note("job_retry_in", id.to_s)
    raise StickyError, "retry_in #{id}"
  end
end

class RetryInKillJob < ActiveJob::Base
  sidekiq_options retry: 5
  sidekiq_retry_in do |count, exception, msg|
    RunNotes.note("job_retry_in_kill_block", "#{count} #{exception.class} #{msg["wrapped"]} #{msg["args"].first["arguments"].inspect}")
    :kill
  end
  sidekiq_retries_exhausted do |msg, exception|
    RunNotes.note("job_retry_in_kill_exhausted", "#{msg["class"]} #{exception.message} retry_count=#{msg["retry_count"]}")
  end
  def perform(id) = raise(StickyError, "kill #{id}")
end

class RetryInDiscardJob < ActiveJob::Base
  sidekiq_options retry: 5
  sidekiq_retry_in { |count| :discard }
  def perform(id) = raise(StickyError, "discard #{id}")
end

class RetryInNilJob < ActiveJob::Base
  sidekiq_options retry: 1
  sidekiq_retry_in { |count| nil }
  def perform(id) = raise(StickyError, "nil #{id}")
end

class ExhaustedJob < ActiveJob::Base
  sidekiq_options retry: 1
  sidekiq_retries_exhausted do |msg, exception|
    RunNotes.note("job_exhausted", "#{msg["args"].first["arguments"].first} #{exception.class}: #{exception.message} " \
      "retry_count=#{msg["retry_count"]} keys=#{msg.keys.join(",")}")
  end
  def perform(id) = raise(StickyError, "exhausted #{id}")
end

class ExhaustedNotDeadJob < ActiveJob::Base
  sidekiq_options retry: 0, dead: false
  sidekiq_retries_exhausted do |msg, _ex|
    RunNotes.note("job_exhausted_not_dead", msg["args"].first["job_class"])
  end
  def perform(id) = raise(StickyError, "not dead #{id}")
end

# Both blocks from the parent; the child replaces one.
class HookBaseJob < ActiveJob::Base
  sidekiq_options retry: 5
  sidekiq_retry_in { |count| :kill }
  sidekiq_retries_exhausted { |msg, _ex| RunNotes.note("job_inherited_base", msg["wrapped"]) }
end

class HookChildJob < HookBaseJob
  sidekiq_retries_exhausted do |msg, _ex|
    RunNotes.note("job_inherited_child", msg["wrapped"])
    :discard
  end
  def perform(id) = raise(StickyError, "inherited #{id}")
end

# A block that raises falls back to the default.
class HookRaisesJob < ActiveJob::Base
  sidekiq_options retry: 1
  sidekiq_retry_in { |count| raise ArgumentError, "retry_in block" }
  sidekiq_retries_exhausted { |msg, _ex| raise ArgumentError, "exhausted block" }
  def perform(id) = raise(StickyError, "raises #{id}")
end

# An error outside StandardError, of a job and of a native worker.
class ScriptErrorJob < ActiveJob::Base
  sidekiq_options retry: 5
  sidekiq_retry_in do |count, exception|
    RunNotes.note("job_script_error", "#{count} #{exception.class}")
    :discard
  end
  def perform(id) = raise(NotImplementedError, "script #{id}")
end

class ScriptErrorWorker
  include Sidekiq::Job
  sidekiq_options retry: 5
  sidekiq_retry_in do |count, exception|
    RunNotes.note("script_error", "#{count} #{exception.class}")
    :discard
  end
  def perform(id) = raise(NotImplementedError, "script #{id}")
end
