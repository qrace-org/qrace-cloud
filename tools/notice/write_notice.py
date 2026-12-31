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

"""Writes NOTICE, which every package has: the notices of the code that qrace-cloud is derived from, and of the libraries
that its programs hold. Those of the pages are in licenses.txt, which their build writes.

python3 tools/notice/write_notice.py [--check]

With --check it changes nothing, and fails if NOTICE is not what it would write.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NOTICE = ROOT / "NOTICE"
OWN_NOTICES = Path(__file__).with_name("own.txt")

COMPONENTS = ["api", "runner"]
SYSTEMS = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "aarch64-apple-darwin"]

LICENCE_FILE = re.compile(r"((un)?licen[cs]e|copying|copyright|notice)([-.](?!rs$|py$|c$|h$)[\w-]+)*", re.IGNORECASE)
# The packages have the text of this licence, and it asks for no more.
APACHE = "Apache-2.0"

INTRODUCTION = """\
The programs qrace-cloud and qrace-runner hold the libraries below, and Rust's
standard library. A package holds those that its own program needs."""

MIT = """\
Copyright (c) {authors}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def main(arguments: list[str]) -> int:
    """Writes NOTICE, or compares it with what it should be."""
    notice = write_notice(find_libraries())
    if arguments != ["--check"]:
        NOTICE.write_text(notice, encoding="utf-8")
        return 0
    if NOTICE.read_text(encoding="utf-8") == notice:
        return 0
    print("NOTICE is out of date: run `python3 tools/notice/write_notice.py`", file=sys.stderr)
    return 1


def find_libraries() -> list[dict]:
    """Gives Cargo's description of each library that is built into a program on some system, by name."""
    libraries = {}
    for component in COMPONENTS:
        for system in SYSTEMS:
            for package in list_linked(_read_metadata(ROOT / component, system)):
                libraries[package["name"], package["version"]] = package
    return [libraries[key] for key in sorted(libraries)]


def list_linked(metadata: dict) -> list[dict]:
    """Lists the packages of others that end up in what a workspace builds, not those that only help to build it."""
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    waiting = list(metadata["workspace_members"])
    linked = set()
    while waiting:
        package_id = waiting.pop()
        if package_id in linked:
            continue
        linked.add(package_id)
        for dependency in nodes[package_id]["deps"]:
            is_normal = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if is_normal and not _is_macro(packages[dependency["pkg"]]):
                waiting.append(dependency["pkg"])
    return [packages[package_id] for package_id in linked if packages[package_id]["source"]]


def write_notice(libraries: list[dict]) -> str:
    """Puts NOTICE together. Libraries that have the same text share it."""
    apache_names = []
    names_by_text: dict[str, list[str]] = {}
    for package in libraries:
        name = f"{package['name']} {package['version']}"
        texts = read_texts(package)
        if not texts:
            apache_names.append(name)
        for text in texts:
            names_by_text.setdefault(text, []).append(name)
    parts = [OWN_NOTICES.read_text(encoding="utf-8").strip(), INTRODUCTION]
    parts.append(f"Under the Apache License, Version 2.0:\n\n{_indent(apache_names)}")
    for text, names in names_by_text.items():
        parts.append(f"{'-' * 78}\n\n{_indent(names)}\n\n{text}")
    return "\n\n".join(parts) + "\n"


def read_texts(package: dict) -> list[str]:
    """Gives the texts that a library asks to have beside it: none if its licence may be Apache's."""
    folder = Path(package["manifest_path"]).parent
    files = sorted(file for file in folder.rglob("*") if file.is_file() and LICENCE_FILE.fullmatch(file.name))
    files = [file for file in files if "APACHE" not in file.name]
    if is_apache(package["license"]):
        # Apache's licence asks for a library's own NOTICE. Tables that are Unicode's have a licence of their own.
        files = [file for file in files if file.name.startswith("NOTICE") or "UNICODE" in file.name]
    elif not files:
        if package["license"] != "MIT":
            raise ValueError(f"{package['name']} has no licence text")
        return [MIT.format(authors=", ".join(_strip_address(author) for author in package["authors"]))]
    return list(dict.fromkeys(_tidy(file.read_text(encoding="utf-8")) for file in files))


def is_apache(licence: str | None) -> bool:
    """Tells whether a library may be used under Apache's licence alone."""
    if licence is None or " AND " in licence:
        return False
    return APACHE in re.split(r" OR |/", licence)


def _read_metadata(folder: Path, system: str) -> dict:
    command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", system]
    return json.loads(subprocess.run(command, cwd=folder, check=True, capture_output=True, text=True).stdout)


def _is_macro(package: dict) -> bool:
    return any("proc-macro" in target["kind"] for target in package["targets"])


def _strip_address(author: str) -> str:
    return author.split(" <")[0]


def _tidy(text: str) -> str:
    return "\n".join(line.rstrip() for line in text.strip().splitlines())


def _indent(names: list[str]) -> str:
    return "\n".join(f"  {name}" for name in names)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
