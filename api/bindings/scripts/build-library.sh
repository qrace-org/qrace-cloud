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

# Builds the shared library of a crate for the system this runs on, as a package has it, and copies
# it to a file: or the static one, if the name of the file ends in .a.
#
#   build-library.sh <crate> <file>

set -eu

crate=$1
library_file=$2
# A release packs libraries that other computers built, some of them for this system.
if [ -n "${QRACE_KEEPS_LIBRARIES:-}" ]; then
    [ -e "$library_file" ] || { echo "$library_file is missing" >&2; exit 1; }
    exit 0
fi
repository_dir=$(cd "$(dirname "$0")/../.." && pwd)
built_name="lib$(printf '%s' "$crate" | tr - _)"

# The arguments of the linker, if the system needs any.
set --

crate_type=cdylib
case "$(uname -s) $library_file" in
*.a)
    crate_type=staticlib
    built_name="$built_name.a"
    ;;
Darwin*)
    built_name="$built_name.dylib"
    # macOS writes into a library the path it was built at, unless it is given a name.
    set -- -C "link-arg=-Wl,-install_name,@rpath/$(basename "$library_file")"
    ;;
*) built_name="$built_name.so" ;;
esac

# A crate that names its library itself reads here what the package calls it.
QRACE_LIBRARY_NAME=$(basename "$library_file")
export QRACE_LIBRARY_NAME

# The oldest macOS that what is built starts on. Rust takes this one for its own code, but C code is built for the newest
# unless it is told.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"

# A panic names the source it is in, by the path it had where it was built: the paths are written
# without the folders of whoever builds the package, unless flags that do so are given, as in a release.
if [ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ]; then
    cargo_dir=${CARGO_HOME:-$HOME/.cargo}
    rust_dir=$(rustc --print sysroot)
    # Cargo takes its flags with this between them, so that a path may have a space in it.
    separator=$(printf '\037')
    given_flags=$(printf '%s' "${RUSTFLAGS:-}" | tr -s ' ' "$separator")
    export CARGO_ENCODED_RUSTFLAGS="${given_flags:+$given_flags$separator}\
--remap-path-prefix=$(dirname "$repository_dir")=qrace$separator\
--remap-path-prefix=$repository_dir=qrace-cloud$separator\
--remap-path-prefix=$cargo_dir=cargo$separator\
--remap-path-prefix=$rust_dir=rust"
fi

cargo rustc --release --locked --package "$crate" --lib --crate-type "$crate_type" \
    --manifest-path "$repository_dir/Cargo.toml" -- "$@"
mkdir -p "$(dirname "$library_file")"
# macOS kills a program that loads a library written over one it knew: it is a new file each time.
rm -f "$library_file"
cp "${CARGO_TARGET_DIR:-$repository_dir/target}/release/$built_name" "$library_file"
