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

csharp_dir=$(cd "$(dirname "$0")/.." && pwd)
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT

if [ $# -gt 0 ]; then
    package_dir=$(cd "$1" && pwd)
else
    package_dir="$work_dir/packages"
    "$csharp_dir/scripts/build-library.sh"
    dotnet pack "$csharp_dir/src" --output "$package_dir"
    dotnet format "$csharp_dir/src" --no-restore --verify-no-changes
fi

# A folder of its own for what is installed: one of the same version from before would be taken else.
export NUGET_PACKAGES="$work_dir/installed"
export RestoreAdditionalProjectSources="$package_dir"

dotnet new console --framework net8.0 --no-restore --output "$work_dir/program"
dotnet add "$work_dir/program" package Qrace.Cloud --version 2027.1.0-rc.5

# Builds a program with the installed package, into a folder.
build_program() {
    cp "$1" "$work_dir/program/Program.cs"
    dotnet build "$work_dir/program" --output "$2" -warnaserror > "$work_dir/build.txt" ||
        { cat "$work_dir/build.txt" >&2; return 1; }
}

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    echo "The tests:"
    build_program "$csharp_dir/examples/ShareTime.cs" "$work_dir/example"
    EXAMPLE="$work_dir/example/program.dll" dotnet test "$csharp_dir/tests" --logger "console;verbosity=normal"
    dotnet format "$csharp_dir/tests" --no-restore --verify-no-changes
fi

echo "The examples of the README:"
awk -v folder="$work_dir" '
    /^```csharp$/ { file = folder "/Example" ++count ".cs"; next }
    /^```$/ { file = "" }
    file { print > file }
' "$csharp_dir/README.md"
# The first asks a cloud that is not there.
build_program "$work_dir/Example1.cs" "$work_dir/asking"
build_program "$work_dir/Example2.cs" "$work_dir/serving"
cd "$work_dir"
dotnet serving/program.dll | grep "ada@example.com"
