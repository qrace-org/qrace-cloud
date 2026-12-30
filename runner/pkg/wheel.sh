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

# Builds the backend's Python wheel, which holds the program: from `qrace-backend`, `pkg/wheel.sh [folder]`,
# the folder being dist if none is given, with uv and what `pkg/build.sh` needs.

set -e

pkg/build.sh >&2
data=pkg/python/data
rm -rf "$data"
mkdir -p "$data/data/share/man/man1"
cp -R build/share "$data/data/share/qrace-backend"
cp build/manual/*.1 "$data/data/share/man/man1/"
cp LICENSE.txt pkg/python/LICENSE
cp NOTICE pkg/python/NOTICE
# The oldest macOS that the wheel says it is for is the installer's. The program may be compiled for an older one: Cargo is
# told so, or it would compile it again.
macos_version=13.0
if [ "$(uname -s)" = Darwin ] && [ -n "${MACOSX_DEPLOYMENT_TARGET:-}" ]; then
	variable=env.MACOSX_DEPLOYMENT_TARGET
	export MATURIN_PEP517_ARGS="${MATURIN_PEP517_ARGS:-} --config '$variable.value=\"$MACOSX_DEPLOYMENT_TARGET\"' \
		--config $variable.force=true"
	macos_version=$(printf '%s\n' "$macos_version" "$MACOSX_DEPLOYMENT_TARGET" | sort -V | tail -1)
fi
MACOSX_DEPLOYMENT_TARGET=$macos_version uv build --wheel --out-dir "${1:-dist}" pkg/python
