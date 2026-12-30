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

# Finds the shared library, and loads the layer that is generated over it.

require 'rbconfig'

class Qrace::Cloud
  # Gives the path of the shared library that comes with the gem, for the system this runs on.
  def self.find_library
    is_mac = RbConfig::CONFIG['host_os'].start_with?('darwin')
    system = "#{is_mac ? 'macos' : 'linux'}-#{RbConfig::CONFIG['host_cpu']}"
    file = "libqrace_cloud_ffi.#{is_mac ? 'dylib' : 'so'}"
    path = File.expand_path("../../../native/#{system}/#{file}", __dir__)
    raise LoadError, "qrace_cloud has no library for this system: there is no #{path}" unless File.exist?(path)

    path
  end
end

module QraceCloudLayer # :nodoc:
  LIBRARY_PATH = Qrace::Cloud.find_library
end

Qrace::Cloud.private_class_method :find_library

require_relative '../../../generated/qrace_cloud/api'
