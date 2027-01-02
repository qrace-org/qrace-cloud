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
// those after them only count in pairs
const MAX_LETTERS = 0xd800;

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
  after: Text,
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

/**
 * Finds the lines in which two texts differ. Letters that other lines happen to have are not taken for the same, or what is
 * typed here would end up between them.
 */
function findDifference(before: Text, after: Text): ChangeSet {
  const letters = new Map<string, string>();
  const [old, next] = [writeLines(before, letters), writeLines(after, letters)];
  if (letters.size > MAX_LETTERS) {
    const all = { from: 0, to: before.length, insert: after };
    return ChangeSet.of(all, before.length);
  }
  const parts = diff(old, next, { timeout: MAX_DIFF_MILLISECONDS });
  const changes = parts.map(({ fromA, toA, fromB, toB }) => {
    // a line goes with its own end, but the last ones, which have none, with that of the line before
    const isAtEnd = toA === before.lines;
    const from = findOffset(after, fromB, isAtEnd);
    const to = findOffset(after, toB, isAtEnd);
    return {
      from: findOffset(before, fromA, isAtEnd),
      to: findOffset(before, toA, isAtEnd),
      insert: after.slice(from, to),
    };
  });
  return ChangeSet.of(changes, before.length);
}

/** Writes a text with one letter for each line, which is the same for the same lines. */
function writeLines(text: Text, letters: Map<string, string>): string {
  let written = "";
  for (const line of text.iterLines()) {
    if (!letters.has(line)) {
      letters.set(line, String.fromCharCode(letters.size));
    }
    written += letters.get(line);
  }
  return written;
}

/** Where the line of an index begins, from 0, with the end of the line before it if the change is at the end. */
function findOffset(text: Text, index: number, isAtEnd: boolean): number {
  if (index === text.lines) return text.length;
  return Math.max(text.line(index + 1).from - (isAtEnd ? 1 : 0), 0);
}
