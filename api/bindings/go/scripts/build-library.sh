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

# Builds the library for the system this runs on, and puts it and its header where the package looks.

set -eu

go_dir=$(cd "$(dirname "$0")/.." && pwd)
repository_dir=$(cd "$go_dir/../.." && pwd)
case "$(uname -s) $(uname -m)" in
"Darwin arm64") system=darwin_arm64 extension=dylib ;;
"Linux aarch64") system=linux_arm64 extension=so ;;
"Linux x86_64") system=linux_amd64 extension=so ;;
*)
    echo "The package is not built for $(uname -s) on $(uname -m)" >&2
    exit 1
    ;;
esac

native_dir="$go_dir/internal/native"
cp "$repository_dir/crates/interface/c/include/qrace_cloud.h" "$native_dir"
"$go_dir/../scripts/build-library.sh" qrace-cloud-ffi "$native_dir/libqrace_cloud_ffi_$system.$extension"
