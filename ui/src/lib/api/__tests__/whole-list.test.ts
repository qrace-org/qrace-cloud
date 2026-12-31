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

import { expect, it } from "vitest";
import { getWholeList } from "../whole-list";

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
