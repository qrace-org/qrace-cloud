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
import { formatWish, makeRequestAddress } from "../wishes";

it.each<[string, Request["wish"]]>([
  ["1.5 h more for Chemistry", { kind: "time", project_id: "1", qpu_seconds: 5400 }],
  ["New project Chemistry", { kind: "new-project", name: "Chemistry", qpu_seconds: 60 }],
  ["A place in Chemistry", { kind: "membership", project_id: "1" }],
  ["Your own pulses in Chemistry", { kind: "pulses", project_id: "1" }],
])("says %s", (text, wish) => {
  expect(formatWish({ wish, project_name: "Chemistry" } as Request)).toBe(text);
});

it("makes an address that says what to ask for", () => {
  expect(makeRequestAddress("new-project")).toBe("/requests?new=new-project");
  expect(makeRequestAddress("time", "a b")).toBe("/requests?new=time&project=a+b");
});
