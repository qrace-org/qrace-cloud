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

# Builds what the packages hold, for the system this runs on: of each program a folder build/<system>/<name> with what
# goes below /usr. The pages have to be there already, from `npm run build` in ui/.
#
#   tools/package/build.sh [qrace-cloud|qrace-runner]

set -eu

cd "$(dirname "$0")/../.."
root_dir=$PWD
build_dir="$root_dir/build/$(uname -s)"
target_dir="$root_dir/target/$(uname -s)"
pages_dir=ui/dist

build_program() {
    folder=$1
    name=$2
    out="$build_dir/$name"
    rm -rf "${out:?}"
    (cd "$folder" && cargo build --release --locked --package "$name")
    program="$target_dir/release/$name"
    install -d "$out/bin" "$out/share/man/man1" "$out/share/doc/$name" "$out/share/$name" \
        "$out/share/bash-completion/completions" "$out/share/zsh/vendor-completions" \
        "$out/share/fish/vendor_completions.d"
    install -m 0755 "$program" "$out/bin/"
    install -m 0644 LICENSE NOTICE "$out/share/doc/$name/"
    "$program" manual "$out/share/man/man1"
    "$program" completions bash > "$out/share/bash-completion/completions/$name"
    "$program" completions zsh > "$out/share/zsh/vendor-completions/_$name"
    "$program" completions fish > "$out/share/fish/vendor_completions.d/$name.fish"
}

if [ "$(uname -s)" = Darwin ]; then
    # The oldest macOS that the programs are for.
    export MACOSX_DEPLOYMENT_TARGET=13.0
fi
export CARGO_TARGET_DIR="$target_dir"
# The programs name their source files without the folders of whoever builds them. Cargo takes its flags with this between them,
# so that a path may have a space in it.
separator=$(printf '\037')
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$root_dir=qrace-cloud$separator\
--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo$separator\
--remap-path-prefix=$(rustc --print sysroot)=rust"

for program_name in ${1:-qrace-cloud qrace-runner}; do
    case "$program_name" in
    qrace-cloud)
        if [ ! -f "$pages_dir/index.html" ]; then
            echo "there are no pages: run 'npm ci && npm run build' in ui/ first" >&2
            exit 1
        fi
        build_program api qrace-cloud
        install -m 0644 api/examples/cloud.toml "$build_dir"/qrace-cloud/share/qrace-cloud/
        cp -R "$pages_dir" "$build_dir"/qrace-cloud/share/qrace-cloud/pages
        ;;
    qrace-runner)
        build_program runner qrace-runner
        runner/pkg/share.sh "$build_dir/qrace-runner/share/qrace-runner"
        ;;
    *)
        echo "usage: $0 [qrace-cloud|qrace-runner]" >&2
        exit 2
        ;;
    esac
done
