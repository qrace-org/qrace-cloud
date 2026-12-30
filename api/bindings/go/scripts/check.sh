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

# Checks the code of the module, and runs its tests, its example and that of its README.

set -eu

cd "$(dirname "$0")/.."
scripts/build-library.sh
unformatted=$(gofmt -l .)
[ -z "$unformatted" ] || { echo "gofmt would change $unformatted" >&2; exit 1; }
go vet ./...
go test -race -v ./...

echo "The example of the README:"
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
awk '/^```go$/ { is_code = 1; next } /^```$/ { is_code = 0 } is_code' README.md > "$work_dir/main.go"
go build -o "$work_dir/example" "$work_dir/main.go"
output=$(cd "$work_dir" && ./example)
[ -n "$output" ] || { echo "the example of the README prints nothing" >&2; exit 1; }
echo "ok"
