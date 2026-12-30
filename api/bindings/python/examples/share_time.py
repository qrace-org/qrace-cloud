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
"""Starts a cloud on this machine, and shares time on its devices as an administrator.

python share_time.py <folder for its files> <port>
"""

import sys

from qrace.cloud import Cloud, CloudError, CloudServer, ErrorKind, create_token


def main(folder: str, port: str) -> None:
    """Makes a project in a cloud of one's own, and prints it."""
    config = f"""
        server = {{ url = "http://127.0.0.1:{port}", address = "127.0.0.1:{port}", folder = "{folder}/files" }}
        database.url = "sqlite://{folder}/cloud.db"
        accounts.admins = ["ada@example.com"]
    """
    with CloudServer(config) as server:
        # She does all that she may from here, as if she had signed in.
        token = create_token(config, "ada@example.com", is_for_everything=True)
        cloud = Cloud(server.url, token)
        project = cloud.call(
            "create_project", name="Bell pairs", owner_email="ada@example.com", qpu_seconds=60
        )
        print(f"{project['name']} has {project['qpu_seconds']} seconds")
        try:
            cloud.call("get_project", id="none")
        except CloudError as error:
            assert error.kind is ErrorKind.NOT_FOUND
            print(f"refused: {error}")


if __name__ == "__main__":
    main(*sys.argv[1:])
