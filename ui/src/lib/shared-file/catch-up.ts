// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import type { Update } from "@codemirror/collab";
import { diff } from "@codemirror/merge";
import { ChangeSet, Text } from "@codemirror/state";

// after which a difference is found faster, in larger parts
const MAX_DIFF_MILLISECONDS = 500;

/**
 * Makes the updates that lead from one text to another, where nobody knows any more what each change was.
 *
 * @param before - what both had
 * @param after - what the cloud has
 * @param count - how many changes the cloud had between them
 * @param own - the first of these, which came from here
 * @returns as many updates: those from here, one with all that still differs, and empty ones
 */
export function makeUpdates(
  before: Text,
  after: string,
  count: number,
  own: readonly Update[],
): Update[] {
  const withOwn = own.reduce(
    (text, { changes }) => changes.apply(text),
    before,
  );
  const others = { changes: findDifference(withOwn, after), clientID: "" };
  const nothing = { changes: ChangeSet.empty(after.length), clientID: "" };
  const updates = [...own, others];
  while (updates.length < count) updates.push(nothing);
  // without the one of the others, if all came from here
  return updates.slice(0, count);
}

/** Finds the parts in which two texts differ. */
function findDifference(before: Text, after: string): ChangeSet {
  const parts = diff(before.toString(), after, {
    timeout: MAX_DIFF_MILLISECONDS,
  });
  const changes = parts.map(({ fromA, toA, fromB, toB }) => ({
    from: fromA,
    to: toA,
    insert: Text.of(after.slice(fromB, toB).split("\n")),
  }));
  return ChangeSet.of(changes, before.length);
}
