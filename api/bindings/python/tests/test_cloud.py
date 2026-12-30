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
"""A program, a cloud of its own, and what goes between them."""

import json
import pickle
import subprocess
import sys
from pathlib import Path

import pytest
from qrace.cloud import (
    Cloud,
    CloudError,
    CloudServer,
    ErrorKind,
    create_token,
    list_operations,
)

EXAMPLES = Path(__file__).parents[1] / "examples"


def test_a_program_asks_a_cloud(cloud: Cloud) -> None:
    project = cloud.call("create_project", name="Notes ♫", owner_email="root@example.com")

    changed = cloud.call("change_project", id=project["id"], description="On the engine")
    listed = cloud.call("list_projects", all=True, limit=1)
    deleted = cloud.call("delete_project", id=project["id"])

    assert (changed["name"], changed["description"]) == ("Notes ♫", "On the engine")
    assert len(listed["data"]) == 1
    assert deleted is None


def test_circuits_are_checked_before_there_is_a_job(cloud: Cloud) -> None:
    project = cloud.call(
        "create_project", name="Bell pairs", owner_email="root@example.com", qpu_seconds=60
    )
    params = {"circuits": [{"name": "bell", "qasm": "h $0"}], "shots": 1}

    with pytest.raises(CloudError, match="there is no device") as raised:
        cloud.call("check_circuits", name="loke", project_id=project["id"], params=params)

    assert raised.value.kind is ErrorKind.NOT_FOUND


def test_what_a_cloud_gives_goes_into_a_file(cloud: Cloud, tmp_path: Path) -> None:
    file = tmp_path / "me.json"

    cloud.download("get_my_data", file)

    assert json.loads(file.read_text())["user"]["email"] == "root@example.com"


@pytest.mark.parametrize(
    ("operation", "arguments", "kind", "message"),
    [
        ("get_project", {"id": "none"}, ErrorKind.NOT_FOUND, "there is no project"),
        ("get_projcet", {}, ErrorKind.INVALID_INPUT, "no operation"),
        ("get_project", {"nam": 1}, ErrorKind.INVALID_INPUT, "it takes id"),
        ("get_data", {"id": "none"}, ErrorKind.INVALID_INPUT, "download it"),
    ],
)
def test_a_failure_says_what_and_why(cloud, operation, arguments, kind, message) -> None:
    with pytest.raises(CloudError, match=message) as raised:
        cloud.call(operation, **arguments)

    assert raised.value.kind is kind
    assert pickle.loads(pickle.dumps(raised.value)).kind is kind


def test_a_token_is_for_jobs_unless_it_is_for_everything(server: CloudServer, config: str) -> None:
    cloud = Cloud(server.url, create_token(config, "ada@example.com", days=1))

    assert cloud.call("list_jobs")["data"] == []
    with pytest.raises(CloudError) as raised:
        cloud.call("list_projects")
    assert raised.value.kind is ErrorKind.FORBIDDEN
    with pytest.raises(CloudError) as raised:
        Cloud(server.url).call("list_jobs")
    assert raised.value.kind is ErrorKind.UNAUTHENTICATED


def test_a_cloud_is_there_until_it_is_stopped(server: CloudServer, config: str) -> None:
    asked = Cloud(server.url).call("get_health")
    with pytest.raises(CloudError, match="cannot serve on"):
        CloudServer(config)

    server.stop()
    server.stop()

    assert asked["status"] == "ok"
    with pytest.raises(CloudError) as raised:
        Cloud(server.url).call("get_health")
    assert raised.value.kind is ErrorKind.UNAVAILABLE


def test_a_configuration_that_makes_no_sense_is_refused() -> None:
    with pytest.raises(CloudError, match="port") as raised:
        CloudServer("port = 1")

    assert raised.value.kind is ErrorKind.INVALID_INPUT


def test_the_operations_say_what_they_take() -> None:
    operations = {operation["name"]: operation for operation in list_operations()}

    assert operations["get_data"]["takes"] == ["id"]
    assert operations["get_data"]["gives"] == "file"


def test_the_example_shares_time(tmp_path: Path, config: str) -> None:
    port = config.split("127.0.0.1:")[1].split('"')[0]
    example = [sys.executable, EXAMPLES / "share_time.py", tmp_path, port]

    printed = subprocess.run(example, check=True, capture_output=True, text=True).stdout

    assert printed == "Bell pairs has 60.0 seconds\nrefused: there is no project\n"


def test_the_package_has_the_program() -> None:
    program = Path(sys.executable).with_name("qrace-cloud")

    printed = subprocess.run([program, "openapi"], check=True, capture_output=True, text=True)
    misspelt = subprocess.run([program, "strat"], check=False, capture_output=True, text=True)

    assert "/devices" in json.loads(printed.stdout)["paths"]
    assert (misspelt.returncode, "start" in misspelt.stderr) == (2, True)
