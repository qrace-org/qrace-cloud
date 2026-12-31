#!/usr/bin/env bash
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

# Publishes the built book to the gh-pages branch under <version>/, keeping every earlier version.
#
# Beside the versions it writes versions.json, from which docs/theme/versions.js makes the menu of versions.
#
# Usage: docs/publish.sh <version>
#   <version> is "dev" or a release, {year}.{month}.{patch}

set -euo pipefail

BOOK_DIR="docs/book"
PAGES_BRANCH="gh-pages"
REMOTE="origin"
DEV_VERSION="dev"
LATEST_ALIAS="latest"
COMMITTER_NAME="github-actions[bot]"
COMMITTER_EMAIL="41898282+github-actions[bot]@users.noreply.github.com"

main() {
  if [ "$#" -ne 1 ]; then
    echo "usage: $0 <version>" >&2
    exit 2
  fi
  local version="$1"
  if ! [[ "$version" =~ ^(dev|[0-9]{4}\.[0-9]{1,2}\.[0-9]+)$ ]]; then
    echo "'$version' is neither dev nor a release, {year}.{month}.{patch}" >&2
    exit 2
  fi
  local site_dir
  site_dir="$(mktemp -d)"
  # A worktree left behind by a failed run would block the next one.
  trap "git worktree remove --force '$site_dir' 2>/dev/null || true" EXIT

  check_out_site "$site_dir"
  copy_book "$site_dir" "$version"
  write_index "$site_dir"
  push_site "$site_dir" "$version"
}

check_out_site() {
  local site_dir="$1"
  if git fetch --quiet --depth 1 "$REMOTE" "$PAGES_BRANCH" 2>/dev/null; then
    git worktree add --quiet -B "$PAGES_BRANCH" "$site_dir" FETCH_HEAD
  else
    # A local branch with no remote one is a leftover of a failed run.
    git branch --quiet -D "$PAGES_BRANCH" 2>/dev/null || true
    git worktree add --quiet --orphan -b "$PAGES_BRANCH" "$site_dir"
  fi
}

copy_book() {
  local site_dir="$1" version="$2"
  replace_dir "$BOOK_DIR" "$site_dir/$version"
  # .nojekyll stops GitHub Pages from dropping mdBook's files that start with an underscore.
  touch "$site_dir/.nojekyll"

  # The packages link to the latest documentation. Before the first release, which may have candidates, that is dev's.
  local newest_release
  newest_release="$(list_releases "$site_dir" | sed -n 1p)"
  replace_dir "$site_dir/${newest_release:-$DEV_VERSION}" "$site_dir/$LATEST_ALIAS"
}

write_index() {
  local site_dir="$1" newest
  newest="$(list_versions "$site_dir" | sed -n 1p)"
  list_versions "$site_dir" | sed 's/.*/"&"/' | paste -s -d , - | sed 's/.*/[&]/' > "$site_dir/versions.json"
  echo "<!doctype html><meta charset=\"utf-8\"><title>qrace-cloud</title><meta http-equiv=\"refresh\" content=\"0; url=$newest/\"><a href=\"$newest/\">The documentation of qrace-cloud</a>" \
    > "$site_dir/index.html"
}

push_site() {
  local site_dir="$1" version="$2"
  git -C "$site_dir" add --all
  if git -C "$site_dir" diff --cached --quiet; then
    return
  fi
  git -C "$site_dir" -c user.name="$COMMITTER_NAME" -c user.email="$COMMITTER_EMAIL" \
    commit --quiet -m "Publish documentation for $version"
  git -C "$site_dir" push --quiet "$REMOTE" "$PAGES_BRANCH"
}

replace_dir() {
  local source_dir="$1" target_dir="$2"
  rm -rf "$target_dir"
  cp -R "$source_dir" "$target_dir"
}

list_versions() {
  local site_dir="$1"
  if [ -d "$site_dir/$LATEST_ALIAS" ]; then echo "$LATEST_ALIAS"; fi
  list_releases "$site_dir"
  if [ -d "$site_dir/$DEV_VERSION" ]; then echo "$DEV_VERSION"; fi
}

# Newest first; versions are {year}.{month}.{patch}.
list_releases() {
  local site_dir="$1"
  find "$site_dir" -mindepth 1 -maxdepth 1 -type d \
    ! -name '.*' ! -name "$DEV_VERSION" ! -name "$LATEST_ALIAS" -exec basename {} \; |
    sort -t. -k1,1nr -k2,2nr -k3,3nr
}

main "$@"

# The grace of the Lord Jesus Christ be with all the saints. Amen. (Revelation 22:21)
