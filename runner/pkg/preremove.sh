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
# /etc/qrace-backend and /var/lib/qrace-backend stay, as does the qrace-backend account.

set -e

# deb's `upgrade` and rpm's 1 are an upgrade, which postinstall restarts the instances after
case "$1" in
	upgrade | 1) exit 0 ;;
esac

if [ -d /run/systemd/system ]; then
	for link in /etc/systemd/system/*.wants/qrace-backend@*.service; do
		[ -e "$link" ] || continue
		systemctl disable "${link##*/}" || true
	done
	systemctl stop 'qrace-backend@*.service' || true
fi
