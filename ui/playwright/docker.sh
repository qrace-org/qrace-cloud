#!/bin/sh
# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2027
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.

# Tests the built pages in the browser of the CI's image, with a cloud and a runner that are built in another of its images.
# The volume `qrace-browser` keeps what is built.
#
#   ui/playwright/docker.sh [what `playwright test` takes, as the name of a test]

set -eu

cd "$(dirname "$0")/../.."

get_image() {
    sed -n "s|^ *image: \($1:.*\)|\1|p" .gitlab-ci.yml | head -n 1
}

docker run --rm -e CARGO_BUILD_JOBS -v "$PWD":/repo:ro -v qrace-browser:/build -w /repo "$(get_image rust)" sh -ec '
    export CARGO_HOME=/build/cargo
    (cd api && cargo build --locked --target-dir /build/api)
    (cd runner && cargo build --locked --target-dir /build/runner)
    runner/pkg/share.sh /build/share/qrace-runner
    install -D --target-directory /build/bin /build/api/debug/qrace-cloud /build/runner/debug/qrace-runner'
docker run --rm --init --ipc=host --user "$(id -u):$(id -g)" -e HOME=/tmp -e QRACE_PROGRAMS=/build/bin \
    -v "$PWD":/repo -v qrace-browser:/build:ro -w /repo/ui "$(get_image mcr.microsoft.com/playwright)" \
    npx playwright test "$@"
