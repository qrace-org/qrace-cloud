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

# Builds the library for the system this runs on, and puts it where the gem looks.

set -eu

ruby_dir=$(cd "$(dirname "$0")/.." && pwd)
# Each folder is named after the system and the processor, as Ruby names that.
case "$(uname -s) $(uname -m)" in
"Darwin arm64") system=macos-arm64 extension=dylib ;;
"Linux aarch64" | "Linux x86_64") system="linux-$(uname -m)" extension=so ;;
*)
    echo "The package is not built for $(uname -s) on $(uname -m)" >&2
    exit 1
    ;;
esac

"$ruby_dir/../scripts/build-library.sh" qrace-cloud-ffi "$ruby_dir/native/$system/libqrace_cloud_ffi.$extension"
