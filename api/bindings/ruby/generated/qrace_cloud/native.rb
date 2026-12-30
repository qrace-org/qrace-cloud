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

require 'fiddle'

module QraceCloudLayer
  # The functions of the shared library, which the wrapper over the layer finds.
  module Native
    LIBRARY = Fiddle.dlopen(LIBRARY_PATH)

    CALL = Fiddle::Function.new(
      LIBRARY['qrace_cloud_call'],
      [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    CLIENT_FREE = Fiddle::Function.new(
      LIBRARY['qrace_cloud_client_free'],
      [Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_VOID
    )

    CONNECT = Fiddle::Function.new(
      LIBRARY['qrace_cloud_connect'],
      [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    CREATE_TOKEN = Fiddle::Function.new(
      LIBRARY['qrace_cloud_create_token'],
      [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, -Fiddle::TYPE_CHAR, -Fiddle::TYPE_INT, Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    DOWNLOAD = Fiddle::Function.new(
      LIBRARY['qrace_cloud_download'],
      [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    FREE_STRING = Fiddle::Function.new(
      LIBRARY['qrace_cloud_free_string'],
      [Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_VOID
    )

    GET_VERSION = Fiddle::Function.new(
      LIBRARY['qrace_cloud_get_version'],
      [],
      Fiddle::TYPE_VOIDP
    )

    LAST_ERROR_MESSAGE = Fiddle::Function.new(
      LIBRARY['qrace_cloud_last_error_message'],
      [],
      Fiddle::TYPE_VOIDP
    )

    LIST_OPERATIONS = Fiddle::Function.new(
      LIBRARY['qrace_cloud_list_operations'],
      [Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    SERVER_FREE = Fiddle::Function.new(
      LIBRARY['qrace_cloud_server_free'],
      [Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_VOID
    )

    SERVER_GET_URL = Fiddle::Function.new(
      LIBRARY['qrace_cloud_server_get_url'],
      [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    SERVER_START = Fiddle::Function.new(
      LIBRARY['qrace_cloud_server_start'],
      [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )

    SERVER_STOP = Fiddle::Function.new(
      LIBRARY['qrace_cloud_server_stop'],
      [Fiddle::TYPE_VOIDP],
      Fiddle::TYPE_INT
    )
  end
end
