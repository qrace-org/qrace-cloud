#!/bin/bash
# This code is part of qrace
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE.txt file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.
#
# Compares the speed and memory of this checkout with those of a commit:
# `./dev/compare_performance.sh origin/main`. It builds both, runs the performance suite on each in
# turn, and fails if a measure is more than a tenth worse. QRACE_BACKEND_PERF_RUNS sets the runs of each, 7
# unless set, which take about 35 minutes: with one run each, a commit can fail against itself.

set -e

cd "$(dirname "$0")/.."

commit=$(git rev-parse --verify "${1:?the commit to compare with is missing}^{commit}")
export QRACE_BACKEND_PERF_RUNS="${QRACE_BACKEND_PERF_RUNS:-7}"
mkdir -p "${CARGO_TARGET_DIR:-target}"
CARGO_TARGET_DIR=$(cd "${CARGO_TARGET_DIR:-target}" && pwd)
export CARGO_TARGET_DIR
# In a folder of both, cargo takes what it built last of one for that of the other.
other_target_dir="$CARGO_TARGET_DIR/compared"
work_dir=$(mktemp -d)
trap 'git worktree remove --force "$work_dir/checkout"; rm -rf "$work_dir"' EXIT

echo "Building qrace-backend of $(git log -1 --format='%h %s' "$commit")"
git worktree add --quiet --detach "$work_dir/checkout" "$commit"
(cd "$work_dir/checkout/qrace-backend" && CARGO_TARGET_DIR="$other_target_dir" cargo build --release --locked -p qrace-backend --bin qrace-backend)

echo "Measuring it in turn with this checkout"
QRACE_BACKEND_PERF_AGAINST="$other_target_dir/release/qrace-backend" cargo test --release --locked -p qrace-backend --test performance -- --ignored --nocapture
