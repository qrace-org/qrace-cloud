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
"""Uses quantum devices that are shared over the internet, and shares those of one's own.

`Cloud` asks a cloud for all that its API does: its devices, bookings, projects and jobs. Circuits are
run with `qrace` itself. `CloudServer` is a cloud of one's own, for as long as a program runs.
"""

from qrace.cloud.client import Cloud, list_operations
from qrace.cloud.errors import CloudError, ErrorKind
from qrace.cloud.server import CloudServer, create_token

__all__ = [
    "Cloud",
    "CloudError",
    "CloudServer",
    "ErrorKind",
    "create_token",
    "list_operations",
]
