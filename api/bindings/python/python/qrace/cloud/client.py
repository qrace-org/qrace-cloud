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
"""A program that asks a cloud."""

import json
import os
from typing import Any

from qrace.cloud import _native


class Cloud:
    """A cloud at an address, asked with the token of one user. Several threads may use one.

    Args:
        url: The address, such as `https://cloud.example.com`. It may be without `https` on this
            machine only, as anyone on the way could read the token.
        token: The token. Without one, a cloud can be asked little.

    Raises:
        CloudError: If the address cannot be used. Nothing is asked yet.
    """

    def __init__(self, url: str, token: str | None = None) -> None:
        self._client = _native.Client(url, token)

    def call(self, operation: str, /, **arguments: Any) -> Any:
        """Asks for an operation by its name, such as `call("get_device", name="loke")`.

        Args:
            operation: One of those that `list_operations` lists.
            **arguments: What the operation takes, as values that JSON has.

        Returns:
            What the cloud answers, or None if it only says that it is done.

        Raises:
            CloudError: If there is no such operation, or if the cloud does not do it.
        """
        return json.loads(self._client.call(operation, json.dumps(arguments)))

    def download(self, operation: str, file: str | os.PathLike[str], /, **arguments: Any) -> None:
        """Asks as `call` does, and writes what the cloud gives into a file.

        `download("get_data", "job.npz", id=job_id)` gets all that a job measured. If it fails, no
        file is left.

        Args:
            operation: One of those that `list_operations` lists.
            file: The file to write.
            **arguments: What the operation takes.

        Raises:
            CloudError: As `call` does, or if the file cannot be written.
        """
        self._client.download(operation, json.dumps(arguments), file)


def list_operations() -> list[dict[str, Any]]:
    """Lists what a cloud can be asked.

    Returns:
        For each operation its `name`, what it `does`, the names of the arguments that it `takes`,
        and whether it `gives` `nothing`, a `value` or a `file`.
    """
    return json.loads(_native.list_operations())
