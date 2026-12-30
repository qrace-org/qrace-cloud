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

# Installs the package in a project as a user does, and there runs the tests, the example and that of the README. The
# package is the one given, or else one built now.
#
#   scripts/test.sh [package.tgz]

set -eu

javascript_dir=$(cd "$(dirname "$0")/.." && pwd)
package=$(realpath "${1:-$("$javascript_dir/scripts/build-package.sh")}")
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT

cd "$work_dir"
cp -R "$javascript_dir/tests" "$javascript_dir/examples" "$javascript_dir/tsconfig.json" .
echo '{ "private": true }' > package.json
npm install --silent --offline --no-audit --no-fund "$package"

echo "The types of the tests and of the example:"
tsc="$javascript_dir/node_modules/.bin/tsc"
types="$javascript_dir/node_modules/@types"
"$tsc" --typeRoots "$types"
"$tsc" --ignoreConfig --noEmit --strict --allowJs --checkJs --module nodenext --target es2024 \
    --types node --typeRoots "$types" examples/share-time.mjs
echo "ok"

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    echo "The tests:"
    node --test "$work_dir/tests/*.test.mts"
fi

echo "The example:"
mkdir files
node examples/share-time.mjs "$work_dir/files" 8011 > share_time.txt
printf 'Bell pairs has 60.0 seconds\nrefused: there is no project\n' | diff - share_time.txt
echo "ok"

echo "The example of the README:"
awk '/^```js$/ { is_code = 1; next } /^```$/ { is_code = 0 } is_code' "$javascript_dir/README.md" > readme.mjs
output=$(node readme.mjs)
[ -n "$output" ] || { echo "the example of the README prints nothing" >&2; exit 1; }
echo "ok"
