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

# Creates the qrace-backend account the instances run as, before the files land, so
# /etc/qrace-backend can be its group's. It joins dialout, the SPI rack's serial device's group.

set -e

if ! id qrace-backend >/dev/null 2>&1; then
	useradd --system --home-dir /var/lib/qrace-backend --no-create-home \
		--shell "$(command -v nologin || echo /sbin/nologin)" qrace-backend
fi

if getent group dialout >/dev/null 2>&1; then
	usermod -a -G dialout qrace-backend
fi
