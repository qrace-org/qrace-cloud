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
"""The native module, whose arguments and answers are the text of JSON."""

import os

class Client:
    def __init__(self, url: str, token: str | None) -> None: ...
    def call(self, operation: str, arguments: str) -> str: ...
    def download(self, operation: str, arguments: str, file: str | os.PathLike[str]) -> None: ...

class Server:
    url: str
    def __init__(self, config: str) -> None: ...
    def stop(self) -> None: ...

def create_token(config: str, email: str, is_for_everything: bool, days: int) -> str: ...
def list_operations() -> str: ...
def run_program(arguments: list[str]) -> int: ...
