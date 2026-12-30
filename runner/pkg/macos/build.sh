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

# Packages build/qrace-backend, which pkg/build.sh builds, as a macOS installer: from the repo root, with
# VERSION set, `pkg/macos/build.sh`. SIGN_IDENTITY, a "Developer ID Installer" certificate's
# name, signs it; without one Gatekeeper blocks it.

set -e

[ -n "$VERSION" ] || {
	echo "usage: VERSION=<version> $0" >&2
	exit 1
}

package=qrace-backend
output=dist/$package-$VERSION-macos-$(uname -m).pkg
root=$(mktemp -d)
scripts=$(mktemp -d)
trap 'rm -rf "$root" "$scripts"' EXIT

install -d "$root/usr/local/bin" "$root/usr/local/lib" "$root/usr/local/share/man/man1" \
	"$root/usr/local/share/zsh/site-functions"
cp -R build/qrace-backend "$root/usr/local/lib/$package"
ln -s "../lib/$package/$package" "$root/usr/local/bin/$package"
cp -R build/share "$root/usr/local/share/$package"
install -m 0755 pkg/macos/uninstall.sh "$root/usr/local/share/$package/"
install -m 0644 build/LICENSE.txt build/NOTICE "$root/usr/local/share/$package/"
install -m 0644 build/manual/*.1 "$root/usr/local/share/man/man1/"
install -m 0644 build/completions/zsh "$root/usr/local/share/zsh/site-functions/_$package"
# extended attributes, like a download's quarantine, ship as ._ entries that Installer
# reapplies; com.apple.provenance cannot be removed and stays
xattr -cr "$root"
install -m 0755 pkg/macos/preinstall pkg/macos/postinstall "$scripts/"

mkdir -p dist
pkgbuild --root "$root" \
	--scripts "$scripts" \
	--identifier "se.chalmersnextlabs.$package" \
	--version "$VERSION" \
	--ownership recommended \
	${SIGN_IDENTITY:+--sign "$SIGN_IDENTITY"} \
	"$output"
echo "$output"
