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

# Gives the qrace-runner account its directories, provisions the instance debconf asked for, and
# restarts the running instances after an upgrade. Never calls a package manager: dpkg holds
# its lock while this runs.

set -e

# deb's `configure` with no old version, or rpm's 1
case "$1:$2" in
	configure: | 1:) is_fresh=yes ;;
	*) is_fresh=no ;;
esac

# each instance's folder in /etc/qrace-runner holds its secrets: root's, readable by qrace-runner alone
mkdir -p /etc/qrace-runner /var/lib/qrace-runner
chown root:qrace-runner /etc/qrace-runner
chmod 0750 /etc/qrace-runner
chown qrace-runner:qrace-runner /var/lib/qrace-runner
chmod 0750 /var/lib/qrace-runner

if [ "$1" = configure ] && [ -e /usr/share/debconf/confmodule ] &&
	{ [ "$is_fresh" = yes ] || [ "$DEBCONF_RECONFIGURE" = 1 ]; }; then
	. /usr/share/debconf/confmodule
	db_get qrace-runner/name
	name=$RET
	if [ -n "$name" ]; then
		db_get qrace-runner/device
		device=$RET
		db_get qrace-runner/port
		port=$RET
		db_get qrace-runner/mss_url
		mss_url=$RET
		# stdout is debconf's until db_stop
		/usr/bin/qrace-runner provision "$name" --device "$device" \
			--port "$port" --mss-url "$mss_url" >&2
	fi
	db_stop
fi

if [ -d /run/systemd/system ]; then
	systemctl daemon-reload
	if [ "$is_fresh" = no ]; then
		systemctl try-restart --no-block 'qrace-runner@*.service'
	fi
fi
