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
# Checks the code of the package, unpacks it beside a new program that depends on it, as a user does, and there runs its
# tests, one of which runs the example, and the cloud of the README. The package is the archive given, or else one built
# now.
#
#   scripts/test.sh [archive]

set -eu

dart_dir=$(cd "$(dirname "$0")/.." && pwd)
cd "$dart_dir"
dart pub get --offline
dart format --output none --set-exit-if-changed lib/*.dart lib/src/*.dart example test

archive=$(realpath "${1:-$(scripts/build-package.sh)}")
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
tar -xzf "$archive" -C "$work_dir"

mkdir -p "$work_dir/program/bin" "$work_dir/program/compiled"
cd "$work_dir/program"
cat > pubspec.yaml <<END
name: program
environment:
  sdk: ^3.8.0
dependencies:
  qrace_cloud:
    path: ../qrace_cloud
END
cp "$dart_dir/analysis_options.yaml" .
cp -R "$dart_dir/test" .
cp "$dart_dir/example/share_time.dart" bin
awk '
    /^```dart$/ { count++; file = "bin/readme" count ".dart"; next }
    /^```$/ { file = "" }
    file { print > file }
' "$dart_dir/README.md"
dart pub get --offline
dart analyze --fatal-infos

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    # The package may have the library of several systems.
    echo "import 'dart:ffi'; void main() => print(Abi.current());" > bin/system.dart
    system=$(dart run bin/system.dart)
    dart compile exe bin/share_time.dart -o compiled/share_time
    cp "$work_dir/qrace_cloud/lib/src/native/$system"/* compiled

    echo "The tests:"
    EXAMPLE="$PWD/compiled/share_time" dart run test/cloud_test.dart
fi

echo "The cloud of the README:"
dart run bin/readme2.dart | grep "ada@example.com"
