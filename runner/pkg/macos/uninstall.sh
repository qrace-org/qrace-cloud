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

# macOS installers have no uninstall: `sudo /usr/local/share/qrace-runner/uninstall.sh`. Stops and
# removes this binary's instances' LaunchDaemons, and leaves /usr/local/etc/qrace-runner,
# /usr/local/var/qrace-runner and the _qrace_runner account, which hold the instances' secrets and bookings.

set -e

[ "$(id -u)" = 0 ] || {
	echo "run it with sudo" >&2
	exit 1
}

for plist in /Library/LaunchDaemons/se.chalmersnextlabs.qrace-runner.*.plist; do
	[ -e "$plist" ] || continue
	launchctl bootout "system/$(basename "$plist" .plist)" 2>/dev/null || true
	rm -f "$plist"
done
rm -f /usr/local/bin/qrace-runner /usr/local/share/man/man1/qrace-runner.1 /usr/local/share/man/man1/qrace-runner-*.1 \
	/usr/local/share/zsh/site-functions/_qrace-runner
rm -rf /usr/local/lib/qrace-runner
rm -rf /usr/local/share/qrace-runner
pkgutil --forget se.chalmersnextlabs.qrace-runner >/dev/null 2>&1 || true
echo "qrace-runner: removed; the instances' config and data are still in /usr/local/etc/qrace-runner, /usr/local/var/qrace-runner."
