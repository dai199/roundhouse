# frozen_string_literal: true
# ActionMailer's sending delivery methods, as Mail's `delivery_method :smtp` / `:sendmail` / `:file` send a message:
# the encoded message (`Message#encoded`) to its envelope, from its first From address.
require "socket"
require "securerandom"
require "open3"

# Mail's error for a sendmail that exits non-zero, which an app may rescue by name.
module Mail
  class DeliveryError < StandardError
  end
end

module ActionMailer
  module Delivery
    def self.deliver(method, mail, smtp_settings)
      date = Time.now.strftime("%a, %d %b %Y %H:%M:%S %z")
      host = Socket.gethostname
      message_id = SecureRandom.hex(7) + "_" + Process.pid.to_s + "@" + host + ".mail"
      boundary = "--==_mimepart_" + SecureRandom.hex(7) + "_" + Process.pid.to_s
      text = mail.encoded(date, message_id, boundary)
      from = (mail.from || []).first.to_s
      to = mail.envelope_to
      if method == :smtp
        Delivery.smtp(smtp_settings, text, from, to)
      elsif method == :sendmail
        Delivery.sendmail(text, from, to)
      elsif method == :file
        Delivery.file(text, to)
      else
        raise ArgumentError, "Invalid delivery method #{method.inspect}"
      end
      nil
    end

    # Mail's SMTP delivery: STARTTLS when the server offers it and `enable_starttls_auto` is on, then the
    # authentication the settings name.
    def self.smtp(settings, text, from, to)
      # Not at load: net-smtp is a bundled gem a Ruby may not have installed, and only an SMTP delivery needs it.
      require "net/smtp"
      smtp = Net::SMTP.new(settings[:address].to_s, settings[:port].to_i)
      # Not left to Net::SMTP's own `:auto`: Mail turns STARTTLS off unless `enable_starttls_auto` is set.
      smtp.disable_starttls unless settings[:enable_starttls_auto] == true
      user = settings[:user_name]
      domain = settings[:domain].to_s
      started = if user.nil?
        smtp.start(domain)
      else
        auth = settings[:authentication]
        smtp.start(domain, user.to_s, settings[:password].to_s, auth.nil? ? :plain : auth.to_s.to_sym)
      end
      begin
        started.send_message(text, from, *to)
      ensure
        started.finish
      end
      nil
    end

    # Mail's sendmail delivery: `/usr/sbin/sendmail -i -f <from> -- <to…>`, the message on its stdin with LF lines,
    # and `Mail::DeliveryError` when it exits non-zero.
    def self.sendmail(text, from, to)
      command = ["/usr/sbin/sendmail", "-i", "-f", from, "--"] + to
      body = text.gsub("\r\n", "\n")
      # Not IO.popen: Spinel takes Open3 for a child's stdin.
      _out, _err, status = Open3.capture3(*command, stdin_data: body.end_with?("\n") ? body : body + "\n")
      code = status.exitstatus
      raise Mail::DeliveryError, "Delivery failed with exitstatus #{code}: #{command.inspect}" unless code == 0
      nil
    end

    # Mail's file delivery: the message, then a blank line, appended to `tmp/mails/<address>` under the app's root
    # for each distinct recipient.
    def self.file(text, to)
      tmp = File.join(Rails.root.to_s, "tmp")
      dir = File.join(tmp, "mails")
      Dir.mkdir(tmp) unless Dir.exist?(tmp)
      Dir.mkdir(dir) unless Dir.exist?(dir)
      to.uniq.each { |address| File.write(File.join(dir, File.basename(address)), text + "\r\n\r\n", mode: "a") }
      nil
    end
  end
end
