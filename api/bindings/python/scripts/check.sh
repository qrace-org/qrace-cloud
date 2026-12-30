#!/bin/sh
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

# Runs the tests of the package, and checks its code.

set -eu

cd "$(dirname "$0")/.."
uv run --locked --python 3.12 pytest
uvx ruff@0.17.8 check .
uvx ruff@0.17.8 format --check .
