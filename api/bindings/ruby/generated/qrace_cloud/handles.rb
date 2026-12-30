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

require_relative 'native'
require_relative 'runtime'

module QraceCloudLayer
  # A program's way to a cloud, with the token of one user. Several threads may use one.
  class Client < NativeHandle
    FREE = Native::CLIENT_FREE
    # Whether several threads may read one at the same time.
    IS_SHARED = true
  end

  # A cloud that is served on threads of its own until it is stopped.
  class Server < NativeHandle
    FREE = Native::SERVER_FREE
    # Whether several threads may read one at the same time.
    IS_SHARED = true
  end
end
