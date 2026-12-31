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

# Unpacks the archive for macOS in a folder that it deletes in the end, starts a cloud and a runner with a simulated chip from
# it, and connects the two.
#
#   tools/package/check-archive.sh

set -eu

cd "$(dirname "$0")/../.."
folder=$(mktemp -d)
tar -xzf dist/qrace-cloud-*-macos-*.tar.gz -C "$folder" --strip-components 1
cd "$folder"
export PATH="$folder/bin:$PATH"
url=http://127.0.0.1:18012
trap 'kill $(jobs -p); wait; rm -rf "$folder"' EXIT

cat > cloud.toml <<END
server = { url = "$url", address = "127.0.0.1:18012", folder = "files", pages = "share/qrace-cloud/pages" }
database.url = "sqlite://cloud.db"
END
qrace-cloud start > cloud.log 2>&1 &
curl --silent --fail --retry 20 --retry-delay 1 --retry-connrefused --output /dev/null "$url/api/v1/health"
curl --silent --show-error --fail "$url/" | grep -q '<div id="root">'

$(qrace-cloud new-chip sim_1q) --device sim_1q --folder . > /dev/null
qrace-runner start --host 127.0.0.1 --port 18010 --env-file sim_1q/runner.env > runner.log 2>&1 &
for _ in $(seq 60); do
    if grep -q "sim_1q has a link" cloud.log; then
        echo "The programs of the archive start, and the runner connects to the cloud."
        exit
    fi
    sleep 1
done
cat cloud.log runner.log >&2
echo "the runner has not connected to the cloud" >&2
exit 1
