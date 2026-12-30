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

# Builds build/qrace-backend, the folder the packages install as /usr/lib/<package>, or
# /usr/local/lib/<package> on macOS: the qrace-backend binary, built for this machine's OS and
# architecture.
# Cargo builds qrace-control and qrace-tuner from the folders beside this one. From `qrace-backend`:
# `pkg/build.sh`

set -e

out=build/qrace-backend

command -v cargo >/dev/null 2>&1 || {
	echo "building qrace-backend needs a Rust toolchain: https://rustup.rs" >&2
	exit 1
}
if [ "$(uname -s)" = Darwin ]; then
	# the oldest macOS the installer is for; the C it holds is built for it too
	export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
fi

# Its symbols are left out here and not in the profile, with which Cargo would share nothing it built for the libraries.
cargo rustc --release --locked -p qrace-backend --bin qrace-backend -- -C strip=symbols
rm -rf "$out"
mkdir -p "$out"
install -m 0755 "${CARGO_TARGET_DIR:-target}/release/qrace-backend" "$out/qrace-backend"
if [ "$(uname -s)" = Linux ]; then
	# the oldest glibc that has all the binary calls, which the packages ask for
	glibc=$(objdump -T "$out/qrace-backend" | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -V | tail -1)
	[ -n "$glibc" ] || {
		echo "objdump does not say which glibc the binary needs" >&2
		exit 1
	}
	echo "$glibc" >build/glibc
fi

pkg/share.sh build/share
# package.sh packs in a container that has this folder only, where NOTICE leads out of it.
cp LICENSE.txt NOTICE build/

# the pages of the manual, and what shells complete the commands with
rm -rf build/manual build/completions
mkdir -p build/manual build/completions
"$out/qrace-backend" manual build/manual
for shell in bash zsh fish; do
	"$out/qrace-backend" completions "$shell" >"build/completions/$shell"
done
echo "$out"
