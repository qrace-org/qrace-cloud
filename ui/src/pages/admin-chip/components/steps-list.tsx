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

import { StatusBadge } from "@/components/ui/status-badge";
import {
  formatNode,
  getNodeStatus,
  type RecalibrationNode,
} from "@/lib/api/calibrations";
import { cn } from "@/lib/utils";

/** Lists the steps of a calibration, with how each goes and what it failed for. */
export function StepsList({ nodes, className }: Props) {
  return (
    <ol className={cn("text-sm", className)}>
      {nodes.map((node, index) => (
        <li
          // a calibration can have the same step twice
          key={index}
          className="flex break-inside-avoid items-center justify-between gap-3 border-b border-border/70 py-2"
        >
          <span className="min-w-0">
            <span className="block first-letter:uppercase">
              {formatNode(node.name)}
            </span>
            {node.failed.length > 0 && (
              <span className="block text-xs text-destructive [overflow-wrap:anywhere]">
                Failed for {node.failed.join(", ")}
              </span>
            )}
          </span>
          <StatusBadge status={getNodeStatus(node)} />
        </li>
      ))}
    </ol>
  );
}

interface Props {
  nodes: RecalibrationNode[];
  className?: string;
}
