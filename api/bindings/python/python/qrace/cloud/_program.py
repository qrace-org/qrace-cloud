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
"""The program `qrace-cloud`, which `qrace cloud` runs."""

import signal
import sys

from qrace.cloud import _native


def main() -> int:
    """Does what the command line says, and gives the status to exit with."""
    # Python would keep the first Ctrl-C to itself. The program stops on it as it should.
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    return _native.run_program(["qrace-cloud", *sys.argv[1:]])
