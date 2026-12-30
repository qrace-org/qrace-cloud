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

# Runs build.sh on Linux, in an image whose glibc is old: the programs run on that glibc and on every later one. All that it
# downloads and builds stays in target/.
#
#   tools/package/build-linux.sh [qrace-cloud|qrace-runner]

set -eu

rust_version=1.100.1
image=quay.io/pypa/manylinux_2_28_$(uname -m | sed 's/arm64/aarch64/'):2026.12.26-1
root_dir=$(cd "$(dirname "$0")/../.." && pwd)

docker run --rm --volume "$root_dir:/work" --workdir /work \
    --env RUST_VERSION="$rust_version" --env OWNER="$(id -u):$(id -g)" --env CARGO_BUILD_JOBS \
    --env CARGO_HOME=/work/target/Linux/cargo --env RUSTUP_HOME=/work/target/Linux/rustup \
    "$image" sh -euc '
        trap "chown -R $OWNER build/Linux target/Linux" EXIT
        curl --proto "=https" --tlsv1.2 --silent --show-error --fail https://sh.rustup.rs |
            sh -s -- -y --quiet --no-modify-path --profile minimal --default-toolchain "$RUST_VERSION"
        PATH="$CARGO_HOME/bin:$PATH" tools/package/build.sh "$@"
    ' build "$@"
