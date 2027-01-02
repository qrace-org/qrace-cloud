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
import {
  findIncludedFiles,
  findIncludedNames,
  insertIncludedFiles,
} from "../includes";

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

it("puts a file and what it includes in place of its line, and keeps the lines after it", () => {
  const qasm = 'include "stdgates.inc";\ninclude "a.qasm";\nqubit q;\na q;';
  const files = [
    {
      name: "a.qasm",
      path: "a.qasm",
      text: 'OPENQASM 3.0; // a comment\ninclude "b.qasm";\n/* why */ @note\ngate a t {\n  b t;\n}',
    },
    { name: "b.qasm", path: "b.qasm", text: "gate b t { h t; }" },
  ];

  const joined = insertIncludedFiles(qasm, files);

  expect(joined.split("\n").map((line) => line.trim())).toEqual([
    'include "stdgates.inc";',
    "gate b t { h t; } gate a t { b t; }",
    "qubit q;",
    "a q;",
  ]);
});

it("puts a file there once, also one that includes itself", () => {
  const text = 'include "a.qasm"; gate a t { h t; }';
  const qasm = 'include "a.qasm"; include "a.qasm"; // include "a.qasm";';

  const joined = insertIncludedFiles(qasm, [
    { name: "a.qasm", path: "a.qasm", text },
  ]);

  expect(joined.match(/gate a/g)).toHaveLength(1);
  expect(joined).toMatch('// include "a.qasm";');
});

it("leaves a file that is not there as it is", () => {
  expect(insertIncludedFiles('include "c.qasm";', [])).toBe(
    'include "c.qasm";',
  );
});
