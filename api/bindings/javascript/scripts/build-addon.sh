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

# Builds the addon for the system this runs on and puts it, with the generated layer that loads it, where the package
# looks: native/<system>.

set -eu

javascript_dir=$(cd "$(dirname "$0")/.." && pwd)
case "$(uname -s) $(uname -m)" in
"Darwin arm64") system=darwin-arm64 ;;
"Linux aarch64") system=linux-arm64 ;;
"Linux x86_64") system=linux-x64 ;;
*)
    echo "The package is not built for $(uname -s) on $(uname -m)" >&2
    exit 1
    ;;
esac
native_dir="$javascript_dir/native/$system"

"$javascript_dir/../scripts/build-library.sh" qrace-cloud-node "$native_dir/qrace_cloud.node"
cp "$javascript_dir/generated/qrace_cloud/index.js" "$native_dir/index.js"
