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

import { expect, it } from "vitest";
import { findFreePath, getCircuitName, makeTree } from "../paths";

it("puts files into the folders of their paths", () => {
  const files = ["a.qasm", "x/b.qasm", "x/y/c.qasm"].map((path) => ({ path }));

  const tree = makeTree(files);

  expect(tree.files).toEqual([files[0]]);
  const [x] = tree.folders;
  expect([x.name, x.files]).toEqual(["x", [files[1]]]);
  expect(x.folders[0]).toMatchObject({ path: "x/y", files: [files[2]] });
});

it("finds a path that no file has", () => {
  const files = [{ path: "bell.qasm" }, { path: "bell-2.qasm" }];

  expect(findFreePath("bell", files)).toBe("bell-3.qasm");
  expect(findFreePath("x/bell.qasm", files)).toBe("x/bell.qasm");
});

it("names a circuit by its file", () => {
  expect(getCircuitName("pairs/bell.qasm")).toBe("bell");
});
