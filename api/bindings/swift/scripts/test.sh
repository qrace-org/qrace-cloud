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
#
# Builds the library, and runs the tests, the example and that of the README in a new program that depends on the package.

set -eu

swift_dir=$(cd "$(dirname "$0")/.." && pwd)
"$swift_dir/scripts/build-library.sh"
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
# Swift names a package for its folder.
ln -s "$swift_dir" "$work_dir/qrace-cloud"

mkdir -p "$work_dir/program/Sources/program" "$work_dir/program/Tests" "$work_dir/files"
cd "$work_dir/program"
cp -R "$swift_dir/tests" Tests/ProgramTests
cp "$swift_dir/examples/share_time.swift" Sources/program/main.swift
cat > Package.swift <<END
// swift-tools-version: 6.0
import PackageDescription

let packages: [Target.Dependency] = [.product(name: "QraceCloud", package: "qrace-cloud")]
let package = Package(
    name: "program",
    platforms: [.macOS(.v14)],
    dependencies: [.package(path: "../qrace-cloud")],
    targets: [
        .executableTarget(name: "program", dependencies: packages),
        .testTarget(name: "ProgramTests", dependencies: packages),
    ]
)
END

echo "The tests:"
swift test -Xswiftc -warnings-as-errors

echo "The example:"
swift run --quiet program "$work_dir/files" 8011 > "$work_dir/share_time.txt"
printf 'Bell pairs has 60.0 seconds\nrefused: there is no project\n' | diff - "$work_dir/share_time.txt"
echo "ok"

echo "The example of the README:"
awk '/^```swift$/ { is_code = 1; next } /^```$/ { is_code = 0 } is_code' "$swift_dir/README.md" \
    > Sources/program/main.swift
output=$(swift run --quiet program)
[ -n "$output" ] || { echo "the example of the README prints nothing" >&2; exit 1; }
echo "ok"
