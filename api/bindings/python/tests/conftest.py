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
"""A cloud for the tests."""

import socket
from collections.abc import Iterator
from pathlib import Path

import pytest
from qrace.cloud import Cloud, CloudServer, create_token


@pytest.fixture
def config(tmp_path: Path) -> str:
    """The configuration of a cloud on a port that was free a moment ago."""
    with socket.create_server(("127.0.0.1", 0)) as taken:
        port = taken.getsockname()[1]
    return f"""
        server = {{ url = "http://127.0.0.1:{port}", address = "127.0.0.1:{port}", folder = "{tmp_path}" }}
        database.url = "sqlite://{tmp_path}/cloud.db"
        accounts.admins = ["root@example.com"]
    """


@pytest.fixture
def server(config: str) -> Iterator[CloudServer]:
    """A cloud that is served."""
    with CloudServer(config) as server:
        yield server


@pytest.fixture
def cloud(server: CloudServer, config: str) -> Cloud:
    """The cloud as its administrator asks it."""
    token = create_token(config, "root@example.com", is_for_everything=True)
    return Cloud(server.url, token)
