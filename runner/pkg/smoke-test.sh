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

# Provisions an instance of a device on clusters and two of simulated devices, with the
# installed package, and runs qrace-backend for each, then starts its heavy worker for half a minute,
# which reads every config and, for a simulated device, starts its twin, failing if it stops
# or panics; the device on clusters, whose configs are the examples, connects to none until a
# job runs. It needs no MSS: as root, from the repo root, `pkg/smoke-test.sh`

set -e

if [ "$(uname -s)" = Darwin ]; then
	etc_dir=/usr/local/etc/qrace-backend
	PATH="/usr/local/bin:$PATH"
else
	etc_dir=/etc/qrace-backend
fi

for device in cluster sim_1q sim_2q; do
	name=smoke_$device
	qrace-backend provision "$name" --device "$device" >/dev/null
	cp tests/fixtures/mss_public_key.pem "$etc_dir/$name/public-mss-key.pem"
	QRACE_BACKEND_ENV_FILE="$etc_dir/$name/backend.env" qrace-backend --help
	log=$(mktemp)
	QRACE_BACKEND_ENV_FILE="$etc_dir/$name/backend.env" qrace-backend worker --kind heavy >"$log" 2>&1 &
	worker=$!
	sleep 30
	# a worker that cannot read or start what it needs stops
	if ! kill "$worker" 2>/dev/null; then
		cat "$log" >&2
		echo "the heavy worker of $name stopped within half a minute" >&2
		exit 1
	fi
	wait "$worker" 2>/dev/null || true
	if grep -q panicked "$log"; then
		cat "$log" >&2
		echo "the heavy worker of $name panicked" >&2
		exit 1
	fi
done
