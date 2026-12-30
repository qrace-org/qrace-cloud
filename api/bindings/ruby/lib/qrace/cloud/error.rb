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
  # A cloud did not do what it was asked, in its own words if it answered.
  class Error < StandardError
    # The kinds that the library names otherwise.
    KINDS = { internal_error: :internal, io_error: :io }.freeze
    private_constant :KINDS

    # What went wrong, as a program may want to tell it apart: `:invalid_input`, `:unauthenticated`, `:forbidden`,
    # `:not_found`, `:conflict`, `:too_many_requests`, `:unavailable`, `:io` or `:internal`.
    attr_reader :kind

    # Makes the error of what the library says of a call that failed.
    def initialize(status, message, *)
      super(message)
      @kind = KINDS.fetch(status, status)
    end
  end
end
