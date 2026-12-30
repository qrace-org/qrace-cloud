// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

// the most that the cloud gives at once
const LIMIT = 200;

/** Reads a list part by part, until it is whole. */
export async function getWholeList<T>(
  readPart: (part: Part) => Promise<T[]>,
): Promise<T[]> {
  const items: T[] = [];
  for (;;) {
    const part = await readPart({ skip: items.length, limit: LIMIT });
    items.push(...part);
    if (part.length < LIMIT) return items;
  }
}

interface Part {
  skip: number;
  limit: number;
}
