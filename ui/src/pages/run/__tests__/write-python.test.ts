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
import { writePython } from "../components/write-python";

const SETTINGS = { chip: "loke", shots: 100 };

it("writes a circuit that stands alone into the program", () => {
  const program = writePython({ ...SETTINGS, qasm: "qubit q;" }, "bell.qasm");

  expect(program).toContain('QuantumCircuit.from_qasm("""\nqubit q;\n""")');
});

it("runs nothing that is written in a circuit", () => {
  const qasm = String.raw`qubit q; // \""""); import os #`;

  const program = writePython({ ...SETTINGS, qasm }, "bell.qasm");

  const text = String.raw`qubit q; // \\\"\"\""); import os #`;
  expect(program).toContain(`from_qasm("""\n${text}\n""")`);
});

it("reads a circuit that includes files from its own", () => {
  const qasm = 'include "gates.qasm";';

  const program = writePython({ ...SETTINGS, qasm }, "pairs/bell.qasm");

  expect(program).toContain('QuantumCircuit.from_qasm_file("pairs/bell.qasm")');
});
