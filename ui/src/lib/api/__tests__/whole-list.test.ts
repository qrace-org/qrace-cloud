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

import { expect, it, vi } from "vitest";
import {
  findNextSkip,
  getLoadMore,
  getWholeList,
  LIMIT,
} from "../whole-list";

it("reads a list that is longer than the cloud gives at once", async () => {
  const all = Array.from({ length: 450 }, (_, index) => index);
  const skips: number[] = [];

  const read = await getWholeList(async ({ skip, limit }) => {
    skips.push(skip);
    return all.slice(skip, skip + limit);
  });

  expect(read).toEqual(all);
  expect(skips).toEqual([0, 200, 400]);
});

it("finds where the next part of a list begins, until its end", () => {
  const full = Array.from({ length: LIMIT }, (_, index) => index);

  expect(findNextSkip(full, [full])).toBe(200);
  expect(findNextSkip(full, [full, full])).toBe(400);
  expect(findNextSkip([1], [full, full, [1]])).toBeUndefined();
});

it("loads no more while it loads, after an error and at the end", () => {
  const list = {
    hasNextPage: true,
    isFetching: false,
    isError: false,
    fetchNextPage: vi.fn(),
  };

  expect(getLoadMore(list)).toBe(list.fetchNextPage);
  expect(getLoadMore({ ...list, isFetching: true })).toBeUndefined();
  expect(getLoadMore({ ...list, isError: true })).toBeUndefined();
  expect(getLoadMore({ ...list, hasNextPage: false })).toBeUndefined();
});
