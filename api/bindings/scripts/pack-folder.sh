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

# Packs a folder of a package into an archive that says nothing of the computer it was packed on.
#
#   pack-folder.sh <folder> <archive>

set -eu

folder=$1
archive=$2

# macOS adds a file `._name` for each file with attributes of its own, unless this is set, and its Finder leaves a
# `.DS_Store` in the folders it shows.
export COPYFILE_DISABLE=1
tar --exclude .DS_Store --no-xattrs --numeric-owner -czf "$archive" -C "$(dirname "$folder")" "$(basename "$folder")"
