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
#
# Checks the code of the gem for warnings, installs it as a user does, and runs its tests, one of which runs the example,
# and the cloud of the README. The gem is the one given, or else one built now.
#
#   scripts/test.sh [gem]

set -eu

ruby_dir=$(cd "$(dirname "$0")/.." && pwd)
cd "$ruby_dir"
for file in lib/*/*.rb lib/*/*/*.rb generated/*/*.rb examples/*.rb test/*.rb test/*/*.rb; do
    warnings=$(ruby -wc "$file" 2>&1 | grep -v '^Syntax OK$' || true)
    [ -z "$warnings" ] || { echo "$file: $warnings" >&2; exit 1; }
done

gem=$(realpath "${1:-$(scripts/build-package.sh)}")
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
export GEM_HOME="$work_dir/gems"
gem install --local --no-document "$gem"

if [ -z "${QRACE_SKIPS_TESTS:-}" ]; then
    ruby -w -Itest -e 'Dir["./test/*_test.rb"].each { |file| require file }' -- --verbose
fi

echo "The cloud of the README:"
cd "$work_dir"
awk '/^```ruby$/ { count++; next } /^```$/ { is_over = count == 2 } count == 2 && !is_over' "$ruby_dir/README.md" > cloud.rb
ruby -w cloud.rb | grep "ada@example.com"
