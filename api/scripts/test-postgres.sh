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

# Runs the tests on PostgreSQL, in a container that goes when they have ended. Without this they run on SQLite.
#
#   scripts/test-postgres.sh [argument of cargo test...]

set -eu

name="qrace-cloud-test-$$"
docker run --detach --rm --name "$name" --env POSTGRES_HOST_AUTH_METHOD=trust --publish 127.0.0.1::5432 \
    --tmpfs /var/lib/postgresql/data postgres:17 -c max_connections=500 > /dev/null
trap 'docker stop "$name" > /dev/null' EXIT
# Over the network, as the image starts a server for itself first that only listens on a file.
until docker exec "$name" pg_isready --quiet --host 127.0.0.1; do sleep 1; done
address=$(docker port "$name" 5432/tcp | head -1)

cd "$(dirname "$0")/.."
QRACE_CLOUD_TEST_POSTGRES="postgresql://postgres@$address" cargo test --locked "$@"
