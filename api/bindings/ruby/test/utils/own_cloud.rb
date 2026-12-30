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

require 'minitest/autorun'
require 'qrace/cloud'
require 'socket'
require 'tmpdir'

# A cloud for a test, on a port that was free a moment ago.
class OwnCloud
  ADMIN = 'root@example.com'

  # The folder of its files, which is gone after the test, its port, and the text of its configuration.
  attr_reader :folder, :port, :config

  # Gives a block one that is not started yet.
  def self.prepare
    Dir.mktmpdir('qrace-cloud') { |folder| yield new(folder) }
  end

  # Gives a block one that is served, and its server.
  def self.serve
    prepare { |own| Qrace::Cloud::Server.start(own.config) { |server| yield own, server } }
  end

  def initialize(folder)
    @folder = folder
    @port = find_free_port
    @config = <<~TOML
      server = { url = "http://127.0.0.1:#{port}", address = "127.0.0.1:#{port}", folder = "#{folder}" }
      database.url = "sqlite://#{folder}/cloud.db"
      accounts.admins = ["#{ADMIN}"]
    TOML
  end

  # Makes a client of its administrator.
  def connect_as_admin(server)
    Qrace::Cloud.new(server.url, token: Qrace::Cloud.create_token(config, ADMIN, is_for_everything: true))
  end

  private

  # Finds a port that nothing listens on.
  def find_free_port
    TCPServer.open('127.0.0.1', 0) { |taken| taken.addr[1] }
  end
end
