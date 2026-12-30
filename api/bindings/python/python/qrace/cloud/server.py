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
"""A cloud of one's own."""

from __future__ import annotations

from typing import TYPE_CHECKING

from qrace.cloud import _native

if TYPE_CHECKING:
    from types import TracebackType

    from typing_extensions import Self


class CloudServer:
    """A cloud that is served from when it is made until it is stopped, or its `with` block ends.

    It is for tests and trials, and writes no log. One that is to stay is run by `qrace cloud start`.

    Args:
        config: The text of a configuration file, in TOML.

    Raises:
        CloudError: If the configuration makes no sense, or if the database, the files or the address
            in it cannot be used.
    """

    def __init__(self, config: str) -> None:
        self._server = _native.Server(config)

    @property
    def url(self) -> str:
        """The address of the cloud, as its configuration has it."""
        return self._server.url

    def stop(self) -> None:
        """Stops the cloud once it has answered what it has begun, for at most 10 seconds."""
        self._server.stop()

    def __enter__(self) -> Self:
        """Gives the cloud itself."""
        return self

    def __exit__(
        self,
        exception_type: type[BaseException] | None,
        exception: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        """Stops the cloud."""
        self.stop()


def create_token(
    config: str, email: str, *, days: int = 30, is_for_everything: bool = False
) -> str:
    """Makes a token of a user, for whoever runs a cloud and needs no login.

    Args:
        config: The text of the cloud's configuration. The cloud may be running, or not.
        email: The email of the user, who is created if there is none.
        days: How long the token lives.
        is_for_everything: Whether it does all that the user may, in place of running jobs in the
            project that is theirs alone.

    Returns:
        The token, which the cloud does not keep.

    Raises:
        CloudError: If the user is shut out, or if the token would live too long.
    """
    return _native.create_token(config, email, is_for_everything, days)
