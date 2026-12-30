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

# Packages the built binary with nfpm: from the repo root, with VERSION and ARCH set,
# `pkg/package.sh deb` or `pkg/package.sh rpm`.

set -e

format=$1
[ -n "$format" ] || {
	echo "usage: $0 deb|rpm" >&2
	exit 1
}

mkdir -p dist
sed "s/@glibc@/$(cat build/glibc)/" pkg/nfpm.yaml >build/nfpm.yaml
docker run --rm -e VERSION -e ARCH -v "$PWD":/src -w /src goreleaser/nfpm:v2.48.0 \
	package -f build/nfpm.yaml -p "$format" -t dist/
