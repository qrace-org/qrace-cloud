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
#
# Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

require_relative 'enums'
require_relative 'handles'
require_relative 'native'
require_relative 'runtime'
require_relative 'structs'

module QraceCloudLayer
  # The version of the library this was generated from.
  VERSION = '2027.1.0-rc.5'

  # Raises the error of a call, if it failed.
  def self.check(status)
    return if status.zero?

    raise Qrace::Cloud::Error.new(
      get_choice(STATUS, status),
      read_text(Native::LAST_ERROR_MESSAGE.call.to_i),
      0,
      0,
      nil
    )
  end

  # Reads a text the library gave away, and frees it.
  def self.take_text(address)
    read_text(address)
  ensure
    Native::FREE_STRING.call(address)
  end

  # Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
  #
  # `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
  # cloud only says that it is done. Free it with `qrace_cloud_free_string`.
  def self.call_(client, operation, arguments)
    call([check_handle(client, Client)]) do |arena|
      client_native = (client&.address || 0)
      operation_native = arena.copy_text(operation)
      arguments_native = arena.copy_text(arguments)
      answer_native = arena.allocate(8)
      check(Native::CALL.call(client_native, operation_native, arguments_native, answer_native))
      take_text(read_numbers(answer_native, 1, 8, 'J').first)
    end
  end

  # Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
  #
  # The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
  # null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
  def self.connect(url, token)
    call([]) do |arena|
      url_native = arena.copy_text(url)
      token_native = arena.copy_text(token)
      client_native = arena.allocate(8)
      check(Native::CONNECT.call(url_native, token_native, client_native))
      Client.new(read_numbers(client_native, 1, 8, 'J').first)
    end
  end

  # Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
  #
  # `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
  # how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
  # all that the user may instead. Free it with `qrace_cloud_free_string`.
  def self.create_token(config, email, is_for_everything, days)
    call([]) do |arena|
      config_native = arena.copy_text(config)
      email_native = arena.copy_text(email)
      is_for_everything_native = (is_for_everything ? 1 : 0)
      days_native = check_range(days, 0, 0xFFFF_FFFF, 'days')
      token_native = arena.allocate(8)
      check(Native::CREATE_TOKEN.call(config_native, email_native, is_for_everything_native, days_native, token_native))
      take_text(read_numbers(token_native, 1, 8, 'J').first)
    end
  end

  # Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
  # measured, with `get_data`. If it fails, no file is left.
  def self.download(client, operation, arguments, file)
    call([check_handle(client, Client)]) do |arena|
      client_native = (client&.address || 0)
      operation_native = arena.copy_text(operation)
      arguments_native = arena.copy_text(arguments)
      file_native = arena.copy_text(file)
      check(Native::DOWNLOAD.call(client_native, operation_native, arguments_native, file_native))
      nil
    end
  end

  # The version of the library. The library owns it: do not free it.
  def self.get_version
    call([]) do
      read_text(Native::GET_VERSION.call.to_i)
    end
  end

  # Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
  # names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
  # `qrace_cloud_free_string`.
  def self.list_operations
    call([]) do |arena|
      operations_native = arena.allocate(8)
      check(Native::LIST_OPERATIONS.call(operations_native))
      take_text(read_numbers(operations_native, 1, 8, 'J').first)
    end
  end

  # The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
  # freed.
  def self.server_get_url(server)
    call([check_handle(server, Server)]) do |arena|
      server_native = (server&.address || 0)
      url_native = arena.allocate(8)
      check(Native::SERVER_GET_URL.call(server_native, url_native))
      read_text(read_numbers(url_native, 1, 8, 'J').first)
    end
  end

  # Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
  #
  # `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
  # `qrace cloud start` for a cloud that is to stay.
  def self.server_start(config)
    call([]) do |arena|
      config_native = arena.copy_text(config)
      server_native = arena.allocate(8)
      check(Native::SERVER_START.call(config_native, server_native))
      Server.new(read_numbers(server_native, 1, 8, 'J').first)
    end
  end

  # Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
  def self.server_stop(server)
    call([check_handle(server, Server)]) do
      server_native = (server&.address || 0)
      check(Native::SERVER_STOP.call(server_native))
      nil
    end
  end
end
