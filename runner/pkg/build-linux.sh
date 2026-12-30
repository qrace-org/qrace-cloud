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

# Builds build/qrace-backend for Linux in a Debian or Ubuntu container, installing curl, git, a C and C++
# compiler and Rust where missing: from qrace's root, on Linux,
# `docker run --rm -v "$PWD":/src -w /src/qrace-backend ubuntu:24.04 pkg/build-linux.sh`. The binary needs
# the glibc of the image it is built in, or a later one.

set -e

if ! command -v curl >/dev/null 2>&1 || ! command -v git >/dev/null 2>&1 ||
	! command -v cc >/dev/null 2>&1 || ! command -v c++ >/dev/null 2>&1; then
	apt-get update -qq
	DEBIAN_FRONTEND=noninteractive apt-get install -y -qq curl ca-certificates git gcc g++ \
		libc6-dev make binutils >/dev/null
fi
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
	curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal
fi

pkg/build.sh
