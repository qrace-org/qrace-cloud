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

# Gives the cloud its folders and, if it has none, its configuration, and starts one that runs again after an upgrade.

set -eu

# The configuration has secrets: root writes it, and the cloud alone reads it.
chown root:qrace-cloud /etc/qrace-cloud
chmod 0750 /etc/qrace-cloud
install -d -m 0750 -o qrace-cloud -g qrace-cloud /var/lib/qrace-cloud
if [ ! -e /etc/qrace-cloud/cloud.toml ]; then
    install -m 0640 -g qrace-cloud /usr/share/qrace-cloud/cloud.toml /etc/qrace-cloud/cloud.toml
fi

if [ -d /run/systemd/system ]; then
    systemctl daemon-reload
    systemctl try-restart qrace-cloud.service
fi
