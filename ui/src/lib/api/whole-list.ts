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

import type { UseInfiniteQueryResult } from "@tanstack/react-query";

/** The most that the cloud gives at once. */
export const LIMIT = 200;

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

/** Finds how many entries to skip for the next part of a list, or nothing if the last part was its end. */
export function findNextSkip(
  lastPart: unknown[],
  parts: unknown[][],
): number | undefined {
  return lastPart.length < LIMIT ? undefined : parts.length * LIMIT;
}

/** Gives what loads the next part of a list, unless there is none, one is loading, or the last try failed. */
export function getLoadMore(list: LoadedList): (() => void) | undefined {
  const shouldLoad = list.hasNextPage && !list.isFetching && !list.isError;
  return shouldLoad ? list.fetchNextPage : undefined;
}

type LoadedList = Pick<
  UseInfiniteQueryResult,
  "hasNextPage" | "isFetching" | "isError" | "fetchNextPage"
>;

interface Part {
  skip: number;
  limit: number;
}
