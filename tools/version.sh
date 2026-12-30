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

# Checks that the pages, the API and the runner have one version, which is {year}.{minor}.{patch}, with -rc.{number} for a
# candidate, or gives them all a new one.
#
#   tools/version.sh [new version]

set -eu

cd "$(dirname "$0")/.."

# What tells its own version, the first with the others compared to it. Each Cargo.lock has it from Cargo.
files="api/Cargo.toml runner/Cargo.toml api/openapi/openapi.json runner/crates/runner/openapi/openapi.json
ui/package.json ui/package-lock.json"

# A line with a version, up to the version itself. Other packages have such lines too, but of other versions.
start='^( *"?version"?( =|:) "v?)'

set_version() {
    echo "$2" | grep -qE '^20[0-9]{2}\.[1-9][0-9]*\.(0|[1-9][0-9]*)(-rc\.[1-9][0-9]*)?$' ||
        { echo "'$2' is not {year}.{minor}.{patch}, or that with -rc.{number}" >&2; exit 2; }
    old=$(echo "$1" | sed 's/\./\\./g')
    for file in $files; do
        sed -E "s/$start$old\"/\1$2\"/" "$file" > "$file.new"
        # Written into the file that is there, which keeps its permissions.
        cat "$file.new" > "$file"
        rm "$file.new"
    done
    for folder in api runner; do
        (cd "$folder" && cargo update --quiet --workspace --offline)
    done
}

check_version() {
    is_same=true
    for file in $files; do
        grep -qE "$start$1\"" "$file" || { echo "$file does not have the version $1" >&2; is_same=false; }
    done
    $is_same
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' api/Cargo.toml)
if [ $# -gt 0 ]; then
    set_version "$version" "$1"
    version=$1
fi
check_version "$version"
echo "$version"
