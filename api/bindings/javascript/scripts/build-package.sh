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

# Puts the package together in packages/, with the addon for the system this runs on. Says where it is.

set -eu

javascript_dir=$(cd "$(dirname "$0")/.." && pwd)
cd "$javascript_dir"
npm ci --silent --no-audit --no-fund >&2
npm run --silent build >&2
mkdir -p packages
archive=$(npm pack --silent --pack-destination packages)
echo "$javascript_dir/packages/$archive"
