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

# Builds the documentation in docs/book, and checks its drawings and links. Without an mdbook of its own, Linux on x86_64
# downloads one, as the CI does.
#
#   docs/build.sh

set -eu

version=0.5.4
sha256=5222beabd3e37dc5be0d18ff99b79058469354db5c220153a1b92db5ba12be89
cd "$(dirname "$0")/.."

if ! command -v mdbook > /dev/null; then
    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT
    curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --output "$folder/mdbook.tar.gz" \
        "https://github.com/rust-lang/mdBook/releases/download/v$version/mdbook-v$version-x86_64-unknown-linux-musl.tar.gz"
    echo "$sha256  $folder/mdbook.tar.gz" | sha256sum --check --quiet -
    tar -xzf "$folder/mdbook.tar.gz" -C "$folder"
    PATH="$folder:$PATH"
fi

python3 tools/drawings --check
mdbook build docs
python3 tools/book/check_links.py
