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

# Installs the package in projects as a user does, and there runs the tests, one of which runs the example, and the cloud
# of the README. The package is the one in the folder given, or else one built now.
#
#   scripts/test.sh [folder]

set -eu

java_dir=$(cd "$(dirname "$0")/.." && pwd)
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT

if [ $# -gt 0 ]; then
    package_dir=$(cd "$1" && pwd)
else
    package_dir="$java_dir/packages"
    "$java_dir/scripts/build-library.sh"
    "$java_dir/gradlew" --project-dir "$java_dir" publish
fi

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    echo "The tests:"
    "$java_dir/gradlew" --project-dir "$java_dir/tests" test -Ppackages="$package_dir"
fi

echo "The examples of the README:"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$java_dir/build.gradle.kts")
jar="$package_dir/io/github/qrace-org/qrace-cloud/$version/qrace-cloud-$version.jar"
awk -v folder="$work_dir" '
    /^```java$/ { file = folder "/Example" ++count ".java"; next }
    /^```$/ { file = "" }
    file { print > file }
' "$java_dir/README.md"
cd "$work_dir"
# The first asks a cloud that is not there.
javac --class-path "$jar" -Xlint:all -Werror -d classes Example1.java
java --enable-native-access=ALL-UNNAMED --class-path "$jar" Example2.java | grep "ada@example.com"
