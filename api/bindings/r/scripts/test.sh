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
# Installs the package in a library of its own, as a user does, and runs R's own check, the tests, one of
# which runs the example, and the cloud of the README with it. The package is the archive given, or else one built now.
#
#   scripts/test.sh [archive]

set -eu

# R's check warns of names it cannot show in the locale it runs in.
export LC_ALL=C.UTF-8

r_dir=$(cd "$(dirname "$0")/.." && pwd)
archive=$(realpath "${1:-$("$r_dir/scripts/build-package.sh")}")
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
mkdir "$work_dir/library"
export R_LIBS="$work_dir/library"
Rscript -e 'install.packages(commandArgs(TRUE), lib = Sys.getenv("R_LIBS"), repos = NULL)' "$archive"

if ! tar -xzOf "$archive" qrace.cloud/DESCRIPTION | grep -q "^Packaged: [^;]*; qrace.cloud$"; then
    echo "The package names who built it" >&2
    exit 1
fi

echo "R's own check:"
R CMD check --no-manual --output="$work_dir" "$archive" > "$work_dir/check.txt" ||
    { cat "$work_dir/check.txt" >&2; exit 1; }
if grep "WARNING" "$work_dir/check.txt"; then
    cat "$work_dir/check.txt" >&2
    exit 1
fi
grep "NOTE$\|^Status" "$work_dir/check.txt"
Rscript -e 'for (page in commandArgs(TRUE)) print(tools::checkRd(page))' "$r_dir"/man/*.Rd > "$work_dir/pages.txt"
if [ -s "$work_dir/pages.txt" ]; then
    cat "$work_dir/pages.txt" >&2
    exit 1
fi
echo "ok"

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    for test in "$r_dir"/tests/*.R; do
        echo "$(basename "$test"):"
        TESTS_DIR="$r_dir/tests" Rscript "$test"
    done
fi

echo "The cloud of the README:"
cd "$work_dir"
awk '/^```r$/ { count++; next } /^```$/ { is_over = count == 2 } count == 2 && !is_over' "$r_dir/README.md" > cloud.R
Rscript cloud.R | grep "ada@example.com"
