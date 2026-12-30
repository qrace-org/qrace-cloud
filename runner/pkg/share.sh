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

# Gathers what provisioning copies into an instance, and the script that does it, in a folder: from
# `qrace-backend`, `pkg/share.sh <folder>`. The packages install it as share/qrace-backend, and a
# checkout's `target/share/qrace-backend` is found by what cargo builds.

set -e

folder=$1
[ -n "$folder" ] || {
	echo "usage: $0 <folder>" >&2
	exit 1
}

rm -rf "$folder"
mkdir -p "$folder/examples"
install -m 0755 pkg/provision.sh "$folder/"
install -m 0644 pkg/macos/launchd.plist examples/env.example "$folder/"
install -m 0644 examples/*.example.* \
	tests/fixtures/backend_config.simq1.toml tests/fixtures/backend_config.simq2.toml \
	tests/fixtures/sim_1q.seed.toml tests/fixtures/sim_2q.seed.toml \
	tests/fixtures/dummy-hardware-config.json tests/fixtures/dummy-instruments.yml \
	tests/fixtures/chip_calib_device_config.toml tests/fixtures/chip_node_config.toml \
	tests/fixtures/dummy_spi_config.calib.toml \
	"$folder/examples/"
