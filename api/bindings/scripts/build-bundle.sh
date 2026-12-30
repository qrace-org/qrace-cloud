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

# Builds a crate as a static library for the system this runs on, and puts it with its header into an artifact bundle,
# which is how Swift takes a library that needs no path to be told. The bundle keeps what it has for other systems.
#
#   build-bundle.sh <crate> <header> <folder>/<name of the Swift module>.artifactbundle

set -eu

crate=$1
header=$2
bundle_dir=$3
module=$(basename "$bundle_dir" .artifactbundle)
library="lib$(printf '%s' "$crate" | tr - _).a"
case "$(uname -s) $(uname -m)" in
"Darwin arm64") system=macos-arm64 ;;
"Linux aarch64") system=linux-arm64 ;;
"Linux x86_64") system=linux-x86_64 ;;
*)
    echo "The package is not built for $(uname -s) on $(uname -m)" >&2
    exit 1
    ;;
esac

# Links a static library to one object in which only the functions of the header can be seen from outside. Each library
# has Rust's own code in it, and a program with two of them would have that twice.
hide_symbols() {
    built_library=$1
    work_dir=$(mktemp -d)
    trap 'rm -rf "$work_dir"' EXIT
    # Some of the header is for libraries with a feature that this one is built without.
    cc -E "$header" > "$work_dir/header.txt"
    functions=$(grep -o '\bqrace_[a-z0-9_]*(' "$work_dir/header.txt" | tr -d '(' | sort -u)
    # What none of the functions needs is left out.
    if [ "$(uname -s)" = Darwin ]; then
        # A program on macOS can have few routines that clean up after a panic: all libraries are to share one.
        printf '_%s\n' $functions rust_eh_personality > "$work_dir/functions.txt"
        # shellcheck disable=SC2046
        ld -r -arch arm64 -platform_version macos 14.0 14.0 -exported_symbols_list "$work_dir/functions.txt" \
            $(printf -- '-u _%s ' $functions) "$built_library" -o "$work_dir/library.o"
        strip -S -x "$work_dir/library.o"
        rust_dir=$(rustc --print sysroot)
        # Stable versions of Rust have a tool that does not find its own library.
        DYLD_FALLBACK_LIBRARY_PATH="$rust_dir/lib" \
            "$rust_dir/lib/rustlib/$(rustc --print host-tuple)/bin/rust-objcopy" \
            --weaken-symbol=_rust_eh_personality "$work_dir/library.o"
    else
        printf '%s\n' $functions > "$work_dir/functions.txt"
        # shellcheck disable=SC2046
        ld -r --gc-sections --force-group-allocation $(printf -- '-u %s ' $functions) \
            "$built_library" -o "$work_dir/library.o"
        objcopy --keep-global-symbols="$work_dir/functions.txt" --strip-unneeded "$work_dir/library.o"
    fi
    rm "$built_library"
    ar rcs "$built_library" "$work_dir/library.o"
}

# Prints what the bundle has for a system, whose name for Swift is given too.
describe_library() {
    [ -e "$bundle_dir/$1/$library" ] || return 0
    cat <<END
{
    "path": "$1/$library",
    "supportedTriples": ["$2"],
    "staticLibraryMetadata": {"headerPaths": ["include"], "moduleMapPath": "include/module.modulemap"}
}
END
}

"$(dirname "$0")/build-library.sh" "$crate" "$bundle_dir/$system/$library"
# Those of a release are done already.
[ -n "${QRACE_KEEPS_LIBRARIES:-}" ] || hide_symbols "$bundle_dir/$system/$library"

mkdir -p "$bundle_dir/include"
cp "$header" "$bundle_dir/include"
cat > "$bundle_dir/include/module.modulemap" <<END
module $module {
    header "$(basename "$header")"
    export *
}
END

variants=$(
    describe_library macos-arm64 arm64-apple-macosx
    describe_library linux-arm64 aarch64-unknown-linux-gnu
    describe_library linux-x86_64 x86_64-unknown-linux-gnu
)
cat > "$bundle_dir/info.json" <<END
{
    "schemaVersion": "1.0",
    "artifacts": {
        "$module": {
            "type": "staticLibrary",
            "version": "1.0.0",
            "variants": [
$(printf '%s' "$variants" | sed 's/^}$/},/' | sed '$ s/^},$/}/')
            ]
        }
    }
}
END
