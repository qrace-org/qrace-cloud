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

# Puts the gem together in packages/, for the system this runs on. Says where it is.

set -eu

ruby_dir=$(cd "$(dirname "$0")/.." && pwd)
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT

"$ruby_dir/scripts/build-library.sh" >&2
mkdir -p "$ruby_dir/packages" "$work_dir/native"
cd "$ruby_dir"
cp -R README.md qrace-cloud.gemspec lib generated examples "$work_dir"
cp ../../LICENSE ../../NOTICE "$work_dir"
case "$(uname -s)" in
Darwin) cp -R native/macos-* "$work_dir/native" ;;
*) cp -R "native/linux-$(uname -m)" "$work_dir/native" ;;
esac
cd "$work_dir"
gem build qrace-cloud.gemspec >&2
cp ./*.gem "$ruby_dir/packages"
echo "$ruby_dir/packages/$(ls ./*.gem | sed 's|^./||')"
