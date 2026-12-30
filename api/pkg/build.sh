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

# Builds the program for the system this runs on, as its packages have it, into build/: the program, the pages of its manual
# and what completes its commands in a shell.
#
#   pkg/build.sh

set -eu

cd "$(dirname "$0")/.."
# The oldest macOS that qrace is for.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
cargo build --release --locked -p qrace-cloud

rm -rf build
mkdir -p build/manual build/completions
cp "${CARGO_TARGET_DIR:-target}/release/qrace-cloud" build/
build/qrace-cloud manual build/manual
for shell in bash zsh fish; do
    build/qrace-cloud completions "$shell" > "build/completions/$shell"
done
# The package is put together where only this folder is, and NOTICE is a link out of it.
cp LICENSE NOTICE build/
if [ "$(uname -s)" = Linux ]; then
    # The oldest glibc that has all that the program calls, which the package asks for.
    objdump -T build/qrace-cloud | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -V | tail -1 > build/glibc
    [ -s build/glibc ] || { echo "objdump does not say which glibc the program needs" >&2; exit 1; }
fi
