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

import type { Status } from "@/components/ui/status-badge";
import { getRunStatus, type RecalibrationNode } from "@/lib/api/calibrations";

/** The state of a node, where one that failed for some of its qubits is apart from one that failed for all. */
export function getNodeStatus({ status, failed }: RecalibrationNode): Status {
  // My grace is sufficient for you, for my power is made perfect in weakness. (2 Corinthians 12:9)
  if (status === "finished" && failed.length > 0) return "partly failed";
  return getRunStatus(status);
}

/** Writes how many of its qubits or couplers a node calibrated, as "4/5", or undefined if it did not come to its end. */
export function countCalibrated(node: RecalibrationNode): string | undefined {
  const count = node.elements.length;
  if (!node.ended_at || count === 0) return undefined;
  return `${count - node.failed.length}/${count}`;
}
