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

# Starts a cloud on this machine, and shares time on its devices as an administrator.
#
#   ruby share_time.rb <folder for its files> <port>

require 'qrace/cloud'

# Writes the configuration of a cloud on a port of this machine, with its files in a folder.
def write_config(folder, port)
  <<~TOML
    server = { url = "http://127.0.0.1:#{port}", address = "127.0.0.1:#{port}", folder = "#{folder}/files" }
    database.url = "sqlite://#{folder}/cloud.db"
    accounts.admins = ["ada@example.com"]
  TOML
end

# Makes a project in a cloud, and prints it and what the cloud says of one that is not there.
def share_time(cloud)
  project = cloud.call('create_project', name: 'Bell pairs', owner_email: 'ada@example.com', qpu_seconds: 60)
  puts "#{project['name']} has #{project['qpu_seconds']} seconds"
  cloud.call('get_project', id: 'none')
rescue Qrace::Cloud::Error => error
  raise unless error.kind == :not_found

  puts "refused: #{error.message}"
end

config = write_config(*ARGV)
Qrace::Cloud::Server.start(config) do |server|
  # She does all that she may from here, as if she had signed in.
  token = Qrace::Cloud.create_token(config, 'ada@example.com', is_for_everything: true)
  share_time(Qrace::Cloud.new(server.url, token: token))
end
