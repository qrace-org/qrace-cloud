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
import type { Request } from "@/lib/api/requests";
import { formatAmount, makeRequestAddress } from "../wishes";

it.each<[string | undefined, Request["wish"]]>([
  ["1.5 h", { kind: "time", project_id: "1", qpu_seconds: 5400 }],
  ["1 min", { kind: "new-project", name: "Chemistry", qpu_seconds: 60 }],
  ["20 MiB", { kind: "storage", project_id: "1", bytes: 20 << 20 }],
  [undefined, { kind: "membership", project_id: "1" }],
])("writes the amount as %s", (text, wish) => {
  expect(formatAmount({ wish } as Request)).toBe(text);
});

it("makes an address that says what to ask for", () => {
  expect(makeRequestAddress("new-project")).toBe("/requests?new=new-project");
  expect(makeRequestAddress("time", "a b")).toBe("/requests?new=time&project=a+b");
});
