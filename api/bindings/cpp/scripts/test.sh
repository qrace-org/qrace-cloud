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

# Tests the package as a program has it, unpacked: the archive given, or else one built now.
#
#   scripts/test.sh [archive]

set -eu

cpp_dir=$(cd "$(dirname "$0")/.." && pwd)
archive=${1:-$("$cpp_dir/scripts/build-package.sh")}
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
mkdir "$work_dir/cloud" "$work_dir/files"
tar -xzf "$archive" -C "$work_dir/cloud" --strip-components 1

export PKG_CONFIG_PATH="$work_dir/cloud/lib/pkgconfig"
# The library is to be found where the package has it, and nowhere else.
unset LD_LIBRARY_PATH
flags=$(pkg-config --cflags --libs qrace-cloud)

# Compiles source files, with every warning an error, to a program in the work folder:
# compile <program> <source>...
compile() {
    program=$1
    shift
    # shellcheck disable=SC2086
    "${CXX:-c++}" -std=c++17 -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror \
        "$@" -o "$work_dir/$program" $flags -pthread
}

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    echo "The tests:"
    compile tests "$cpp_dir/tests/main.cpp" "$cpp_dir/tests/second_unit.cpp"
    "$work_dir/tests"
fi

echo "The example:"
compile share_time "$cpp_dir/examples/share_time.cpp"
"$work_dir/share_time" "$work_dir/files" 8011 > "$work_dir/share_time.txt"
printf 'Bell pairs has 60.0 seconds\nrefused: there is no project\n' | diff - "$work_dir/share_time.txt"
echo "ok"

echo "The examples of the README:"
awk -v folder="$work_dir" '
    /^```cpp$/ { file = folder "/example" ++count ".cpp"; next }
    /^```$/ { file = "" }
    file { print > file }
' "$cpp_dir/README.md"
cd "$work_dir/files"
for example in "$work_dir"/example*.cpp; do
    compile example "$example"
    output=$("$work_dir/example")
    [ -n "$output" ] || { echo "$example prints nothing" >&2; exit 1; }
    echo "ok"
done
