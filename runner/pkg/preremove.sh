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

# Stops and disables every instance of this binary before it goes. Their config and data in
# /etc/qrace-runner and /var/lib/qrace-runner stay, as does the qrace-runner account.

set -e

# postinstall restarts the instances after an upgrade
[ "$1" != upgrade ] || exit 0

if [ -d /run/systemd/system ]; then
	for link in /etc/systemd/system/*.wants/qrace-runner@*.service; do
		[ -e "$link" ] || continue
		systemctl disable "${link##*/}" || true
	done
	systemctl stop 'qrace-runner@*.service' || true
fi
