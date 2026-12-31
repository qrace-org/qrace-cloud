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

# Installs the packages for Debian and Ubuntu on the oldest Ubuntu that they are for, and starts both programs. Then it
# installs them again over themselves, as an upgrade does, and removes them, neither of which may take a configuration or data.
#
#   tools/package/check.sh [qrace-cloud|qrace-runner]

set -eu

cd "$(dirname "$0")/../.."

check_package() {
    folder=$1
    name=$2
    docker run --rm --volume "$PWD:/work:ro" --workdir "/work/$folder" --env NAME="$name" \
        --env DEBIAN_FRONTEND=noninteractive ubuntu:22.04 sh -euc '
            find_kept() { find "/etc/$NAME" "/var/lib/$NAME" -type f -exec md5sum {} + | sort; }
            apt-get update -qq
            apt-get install -y -qq --no-install-recommends curl systemd /work/dist/"$NAME"_*.deb > /dev/null
            systemd-analyze verify /lib/systemd/system/"$NAME"*.service
            pkg/smoke-test.sh > /dev/null
            # The image leaves out what a package has for share/doc.
            dpkg-deb --extract /work/dist/"$NAME"_*.deb /tmp/package
            cmp "/tmp/package/usr/share/doc/$NAME/NOTICE" /work/NOTICE
            find_kept > /tmp/before
            apt-get install -y -qq --reinstall /work/dist/"$NAME"_*.deb > /dev/null
            find_kept | cmp /tmp/before
            apt-get purge -y -qq "$NAME" > /dev/null
            find_kept | cmp /tmp/before
            [ -s /tmp/before ] && [ ! -e "/usr/bin/$NAME" ]
        '
    echo "$name installs, starts, is upgraded and is removed."
}

for package in ${1:-qrace-cloud qrace-runner}; do
    case "$package" in
    qrace-cloud) check_package api qrace-cloud ;;
    qrace-runner) check_package runner qrace-runner ;;
    *)
        echo "usage: $0 [qrace-cloud|qrace-runner]" >&2
        exit 2
        ;;
    esac
done
