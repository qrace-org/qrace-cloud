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

# Starts a cloud with the installed package as its service does, and asks it for its health, its pages and, with a token, for
# who asks. It is for a container of the CI: as root, with curl.
#
#   pkg/smoke-test.sh

set -eu

url=http://127.0.0.1:8012
sed -i -e "s|^url = \"https:.*|url = \"$url\"|" -e 's|^admins = .*|admins = ["ada@example.com"]|' /etc/qrace-cloud/cloud.toml

# Runs a command as the cloud's own account.
run_as_cloud() {
    runuser -u qrace-cloud -- "$@"
}

run_as_cloud qrace-cloud start --config /etc/qrace-cloud/cloud.toml &
cloud=$!
trap 'kill "$cloud"; wait "$cloud" || true' EXIT
curl --silent --show-error --fail --retry 20 --retry-delay 1 --retry-connrefused "$url/api/v1/health"
curl --silent --show-error --fail "$url/" | grep '<div id="root">'
token=$(run_as_cloud qrace-cloud token ada@example.com --everything --config /etc/qrace-cloud/cloud.toml)
curl --silent --show-error --fail --header "Authorization: Bearer $token" "$url/api/v1/me" | grep ada@example.com
if run_as_cloud sh -c 'echo >> /etc/qrace-cloud/cloud.toml' 2> /dev/null; then
    echo "the cloud can change its own configuration" >&2
    exit 1
fi
