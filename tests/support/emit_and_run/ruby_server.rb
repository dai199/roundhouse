# ruby_server.rb <socket>: runs the harness's scripts in children that start with the emitted app's libraries loaded.
#
# A request is one JSON line (cwd, env, setup, script, out, err). The answer is the child's wait status, or "fresh"
# when the script was not begun and the caller is to start a Ruby of its own: the app did not itself require a library
# loaded here, which this process would hide, or its setup raised.
require "json"
require "socket"

module RoundhouseRubyServer
  # What every emitted app requires as it starts. A name one stops requiring sends all of them to a fresh Ruby.
  PRELOAD = %w[
    rails-html-sanitizer bigdecimal openssl sqlite3 net/http rack/static uri yaml logger json time erb tempfile
    fileutils stringio digest cgi securerandom open3 timeout socket
  ].freeze
  FRESH = 213

  @counts = Hash.new(0)

  class << self
    def serve(path)
      PRELOAD.each { |lib| require lib }
      server = UNIXServer.new(path)
      trap(:TERM) { exit }
      parent = $$
      at_exit { warn "ruby server: #{@counts[:served]} served, #{@counts[:fresh]} left to a fresh ruby" if $$ == parent }
      Process.warmup
      loop { answer(server) }
    end

    private

    def answer(server)
      client = server.accept
      request = JSON.parse(client.gets)
      pid = fork do
        trap(:TERM, "DEFAULT")
        server.close
        client.close
        run(request)
      end
      Thread.new do
        _, status = Process.wait2(pid)
        fresh = status.exitstatus == FRESH
        @counts[fresh ? :fresh : :served] += 1
        client.puts(fresh ? "fresh" : status.to_i)
        client.close
      end
    end

    def run(request)
      Dir.chdir(request["cwd"])
      $stdin.reopen(File::NULL)
      $stdout.reopen(request["out"], "w")
      $stderr.reopen(request["err"], "w")
      ENV.replace(request["env"])
      ARGV.clear
      $0 = "-e"
      exit!(FRESH) unless started_with_its_own_requires?(request["setup"])
      begin
        eval(request["script"], TOPLEVEL_BINDING, "-e", request["setup"].count("\n") + 1)
      rescue Exception => e
        hide_server_frames(e)
        raise
      end
    end

    def started_with_its_own_requires?(setup)
      root = "#{Dir.pwd}/"
      asked = {}
      # Not a method over `require`: the program could see it, in a backtrace and in `method(:require)`.
      trace = TracePoint.new(:call) do |tp|
        at = caller_locations(2, 1)&.first&.absolute_path
        asked[tp.binding.local_variable_get(:path).to_s] = true if at&.start_with?(root)
      end
      trace.enable(target: Kernel.instance_method(:require)) { eval(setup, TOPLEVEL_BINDING, "-e", 1) }
      PRELOAD.all? { |lib| asked[lib] }
    rescue Exception
      false
    end

    def hide_server_frames(error)
      while error
        error.set_backtrace(error.backtrace.reject { |line| line.start_with?(__FILE__) }) if error.backtrace
        error = error.cause
      end
    end
  end
end

RoundhouseRubyServer.serve(ARGV.shift)
