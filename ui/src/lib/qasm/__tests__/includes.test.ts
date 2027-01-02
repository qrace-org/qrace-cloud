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
import { findIncludedFiles, findIncludedNames } from "../includes";

const FILES: Record<string, string> = {
  "lib/gates.qasm": 'include "more.qasm";',
  "lib/more.qasm": 'include "../pairs/gates.qasm";',
  "pairs/gates.qasm": "gate flip a { x a; }",
};
const readFile = async (path: string) => FILES[path];

it("finds the files that are included, and no libraries", () => {
  const qasm = `include "stdgates.inc";
include "gates.qasm";
  include 'more.qasm' ;
// include "old.qasm";
/* include "older.qasm"; */ qubit q; include "last.qasm";`;

  const names = ["gates.qasm", "more.qasm", "last.qasm"];
  expect(findIncludedNames(qasm)).toEqual(names);
});

it("finds files beside the one that includes them", async () => {
  const qasm = 'include "../lib/gates.qasm";';

  const files = await findIncludedFiles("pairs/bell.qasm", qasm, readFile);

  expect(files.map(({ name, path }) => [name, path])).toEqual([
    ["../lib/gates.qasm", "lib/gates.qasm"],
    ["more.qasm", "lib/more.qasm"],
    ["../pairs/gates.qasm", "pairs/gates.qasm"],
  ]);
});

it("leaves out what is not there, or not in the project", async () => {
  const files = await findIncludedFiles(
    "bell.qasm",
    'include "gone.qasm"; include "../lib/gates.qasm";',
    readFile,
  );

  expect(files).toEqual([]);
});

it("refuses a name that stands for two files", async () => {
  const qasm = 'include "gates.qasm";\ninclude "../lib/again.qasm";';
  const again = async (path: string) =>
    path === "lib/again.qasm" ? 'include "gates.qasm";' : readFile(path);

  const finding = findIncludedFiles("pairs/bell.qasm", qasm, again);

  await expect(finding).rejects.toThrow("pairs/gates.qasm and lib/gates.qasm");
});
