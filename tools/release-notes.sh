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

# Prints what the page of a release says on GitHub, from the changelog. Fails if the tag is not to be released: if it is
# another version than the files have, if a Cargo.toml takes the toolkit from a commit, or if the changelog lacks it. A
# candidate has the section of the version that it is a candidate for, or the unreleased one.
#
#   tools/release-notes.sh v<version>

set -eu

repository=https://github.com/qrace-org/qrace-cloud
tag=$1
cd "$(dirname "$0")/.."

fail() {
    echo "$1" >&2
    exit 1
}

# The section of the changelog whose heading matches, without the heading.
find_section() {
    awk -v heading="$1" '/^## \[/ { is_inside = $0 ~ heading; next } is_inside' CHANGELOG.md
}

version=$(tools/version.sh)
[ "$tag" = "v$version" ] || fail "the tag is $tag, and the files have $version"
if grep -nE '^[^#]*\bgit *=' api/Cargo.toml runner/Cargo.toml >&2; then
    fail "a release takes the toolkit from crates.io, not from a commit"
fi

release=$(echo "${version%-rc.*}" | sed 's/[.]/[.]/g')
case "$version" in
*-rc.*)
    notes=$(find_section "^## \\\\[$release\\\\]")
    [ -n "$notes" ] || notes=$(find_section '^## \\[Unreleased\\]')
    ;;
*) notes=$(find_section "^## \\\\[$release\\\\] - [0-9]") ;;
esac
[ -n "$notes" ] || fail "CHANGELOG.md has no section [${version%-rc.*}] with a date"

toolkit=$(sed -n -E 's/^qrace-control = .*"([0-9][^"]*)".*/\1/p' runner/Cargo.toml)
echo "Made with [qrace](https://github.com/qrace-org/qrace) $toolkit."
# A release's page is not in the repository, so its links have to be whole.
echo "$notes" | sed "s|](\./|]($repository/blob/$tag/|g"
