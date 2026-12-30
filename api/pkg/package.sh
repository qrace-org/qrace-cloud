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

# Puts the package for Debian and Ubuntu together from what build.sh built on Linux, and says where it is.
#
#   pkg/package.sh

set -eu

cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(uname -m | sed -e 's/x86_64/amd64/' -e 's/aarch64/arm64/')
export VERSION ARCH
rm -rf dist
mkdir dist
# Only a build for Linux has it. By itself, as sed would hide that it is not there.
glibc=$(cat build/glibc)
sed "s/@glibc@/$glibc/" pkg/nfpm.yaml > build/nfpm.yaml
docker run --rm --env VERSION --env ARCH --volume "$PWD:/src" --workdir /src goreleaser/nfpm:v2.48.0 \
    package --config build/nfpm.yaml --packager deb --target dist/ >&2
echo "$PWD"/dist/*.deb
