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

# Builds the wheel for the system this runs on, with the program and its manual, and says where it is.

set -eu

python_dir=$(cd "$(dirname "$0")/.." && pwd)
"$python_dir/../../pkg/build.sh" >&2
# The wheel takes what is in here, and pip puts it beside the folder of the program.
rm -rf "$python_dir/qrace.cloud._native.data" "$python_dir/packages"
mkdir -p "$python_dir/qrace.cloud._native.data/data/share/man/man1"
cp "$python_dir"/../../build/manual/*.1 "$python_dir/qrace.cloud._native.data/data/share/man/man1"
uv build --wheel --out-dir "$python_dir/packages" "$python_dir" >&2
echo "$python_dir"/packages/*.whl
