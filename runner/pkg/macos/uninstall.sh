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

# macOS installers have no uninstall: `sudo /usr/local/share/qrace-backend/uninstall.sh`. Stops and
# removes this binary's instances' LaunchDaemons, and leaves /usr/local/etc/qrace-backend,
# /usr/local/var/qrace-backend and the _qrace_backend account, which hold the instances' secrets and bookings.

set -e

[ "$(id -u)" = 0 ] || {
	echo "run it with sudo" >&2
	exit 1
}

for plist in /Library/LaunchDaemons/se.chalmersnextlabs.qrace-backend.*.plist; do
	[ -e "$plist" ] || continue
	launchctl bootout "system/$(basename "$plist" .plist)" 2>/dev/null || true
	rm -f "$plist"
done
rm -f /usr/local/bin/qrace-backend /usr/local/share/man/man1/qrace-backend.1 /usr/local/share/man/man1/qrace-backend-*.1 \
	/usr/local/share/zsh/site-functions/_qrace-backend
rm -rf /usr/local/lib/qrace-backend
rm -rf /usr/local/share/qrace-backend
pkgutil --forget se.chalmersnextlabs.qrace-backend >/dev/null 2>&1 || true
echo "qrace-backend: removed; the instances' config and data are still in /usr/local/etc/qrace-backend, /usr/local/var/qrace-backend."
