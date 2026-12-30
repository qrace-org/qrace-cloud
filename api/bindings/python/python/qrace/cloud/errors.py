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
"""Why a cloud did not do what it was asked."""

import enum


class ErrorKind(enum.Enum):
    """What kind of failure a `CloudError` is, for a program to act on."""

    INVALID_INPUT = "invalid_input"
    UNAUTHENTICATED = "unauthenticated"
    FORBIDDEN = "forbidden"
    NOT_FOUND = "not_found"
    CONFLICT = "conflict"
    TOO_MANY_REQUESTS = "too_many_requests"
    UNAVAILABLE = "unavailable"
    IO = "io"


class CloudError(Exception):
    """Raised by every failing call, in the words of the cloud if it answered.

    Attributes:
        kind: What kind of failure it is.
    """

    def __init__(self, message: str, kind: ErrorKind) -> None:
        super().__init__(message, kind)
        self.kind = kind

    def __str__(self) -> str:
        """The message alone."""
        return str(self.args[0])
