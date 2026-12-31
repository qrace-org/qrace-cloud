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

# Packs what build.sh built into dist/: for Linux qrace-cloud and qrace-runner, for Debian and Ubuntu, and for macOS one
# archive with both programs, to try them.
#
#   tools/package/pack.sh Linux [qrace-cloud|qrace-runner]
#   tools/package/pack.sh Darwin

set -eu

cd "$(dirname "$0")/../.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' api/Cargo.toml | head -1)
ARCH=$(uname -m | sed -e 's/x86_64/amd64/' -e 's/aarch64/arm64/')
export VERSION ARCH

# The oldest glibc that has all that a program calls, which its package asks for.
find_glibc() {
    strings -a "$1" | sed -n 's/^GLIBC_\([0-9.]*\)$/\1/p' | sort -V | tail -1 | grep .
}

pack_deb() {
    folder=$1
    name=$2
    unit=$3
    glibc=$(find_glibc "build/Linux/$name/bin/$name")
    cat tools/package/nfpm.yaml "$folder/pkg/nfpm.yaml" |
        sed -e "s|@name@|$name|" -e "s|@folder@|$folder|" -e "s|@unit@|$unit|" -e "s|@glibc@|$glibc|" > "build/Linux/$name.yaml"
    rm -f dist/"$name"_*.deb
    docker run --rm --env VERSION --env ARCH --volume "$PWD:/src" --workdir /src goreleaser/nfpm:v2.48.0 \
        package --config "build/Linux/$name.yaml" --packager deb --target dist/
}

pack_archive() {
    name=qrace-cloud-$VERSION-macos-$ARCH
    rm -rf "build/Darwin/$name"
    mkdir "build/Darwin/$name"
    cp -R build/Darwin/qrace-cloud/. build/Darwin/qrace-runner/. "build/Darwin/$name"
    COPYFILE_DISABLE=1 tar -czf "dist/$name.tar.gz" -C build/Darwin "$name"
}

mkdir -p dist
case "${1:-}" in
Linux)
    for package in ${2:-qrace-cloud qrace-runner}; do
        case "$package" in
        qrace-cloud) pack_deb api qrace-cloud qrace-cloud.service ;;
        qrace-runner) pack_deb runner qrace-runner qrace-runner@.service ;;
        *)
            echo "there is no package $package" >&2
            exit 2
            ;;
        esac
    done
    ;;
Darwin) pack_archive ;;
*)
    echo "usage: $0 Linux|Darwin" >&2
    exit 2
    ;;
esac
