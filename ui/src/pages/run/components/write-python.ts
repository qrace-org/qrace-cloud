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

import type { Run } from "@/lib/api/jobs";

/** Writes a program that runs the circuit with the toolkit qrace. A token is to be put in. */
export function writePython({ chip, qasm, shots }: Omit<Run, "name">): string {
  return `from qrace import Provider, QuantumCircuit, transpile

provider = Provider("${window.location.origin}/api/v1", "<token>")
backend = provider.get_backend("${chip}")

circuit = QuantumCircuit.from_qasm(r"""
${qasm.trim()}
""")
job = backend.run(transpile(circuit, backend.target()).circuit, shots=${shots})
print(job.result().get_counts())`;
}
