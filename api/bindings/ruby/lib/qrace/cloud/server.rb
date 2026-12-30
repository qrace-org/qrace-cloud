# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.

class Qrace::Cloud
  # A cloud of one's own, which is served from when it is started until it is stopped.
  #
  # It is for tests and trials, and writes no log. One that is to stay is run by the program `qrace cloud start`.
  class Server
    # The address of the cloud, as its configuration has it.
    attr_reader :url

    # Starts a cloud with the text of a configuration file, in TOML. Raises an Error if that makes no sense, or if the
    # database, the files or the address in it cannot be used.
    #
    # With a block, gives it the cloud, stops that at the end, and returns what the block does.
    def self.start(config)
      server = new(QraceCloudLayer.server_start(config))
      return server unless block_given?

      begin
        yield server
      ensure
        server.stop
      end
    end

    private_class_method :new

    def initialize(handle) # :nodoc:
      @handle = handle
      @url = QraceCloudLayer.server_get_url(handle)
    end

    # Stops the cloud once it has answered what it has begun, for at most 10 seconds. A second time does nothing.
    def stop = @handle.close
  end

  # Makes a token of the user with an `email`, for whoever runs a cloud and needs no login. The cloud does not keep it.
  #
  # `config` is the text of the cloud's configuration. The cloud may be running, or not. The user is created if there is
  # none. The token lives for so many `days`, and runs jobs in the project that is the user's alone. If it
  # `is_for_everything`, it does all that the user may instead.
  def self.create_token(config, email, days: 30, is_for_everything: false)
    QraceCloudLayer.create_token(config, email, is_for_everything, days)
  end
end
