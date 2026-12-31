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

import type { RecalibrationNode } from "@/lib/api/calibrations";
import { formatCalibrationName } from "@/lib/calibration-names";
import { formatSeconds } from "@/lib/time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getDependents } from "./graph-layout";
import { NodeResults } from "./node-results";
import { getNodeStatus } from "./node-status";

/** Shows a step of a calibration: how it goes, what it sets, what stands before and after it, and what it found. */
export function NodeCard({
  device,
  recalibrationId,
  nodes,
  place,
  onSelect,
}: Props) {
  const node = nodes[place];
  const duration = getDuration(node);
  const facts = [countElements(node), duration].filter(Boolean);
  const hasResults = node.status === "finished" || node.status === "failed";

  return (
    <section className="grid grid-cols-1 content-start gap-5" aria-label="Step">
      <header className="grid gap-1">
        <h4 className="font-display text-lg font-semibold tracking-tight">
          {formatCalibrationName(node.name)}
        </h4>
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <StatusBadge status={getNodeStatus(node)} />
          {facts.join(" · ")}
        </p>
      </header>
      {hasResults && (
        <NodeResults
          // another step may have other qubits
          key={place}
          device={device}
          recalibrationId={recalibrationId}
          node={node}
          place={place}
        />
      )}
      <dl className="grid gap-3 border-t pt-4 text-sm">
        {node.stores.length > 0 && (
          <Fact label="Sets">
            {node.stores.map((field) => (
              <code
                key={field}
                className="rounded bg-muted px-1.5 py-0.5 text-xs [overflow-wrap:anywhere]"
              >
                {field}
              </code>
            ))}
          </Fact>
        )}
        <NodeLinks
          label="After"
          nodes={nodes}
          places={node.depends_on}
          onSelect={onSelect}
        />
        <NodeLinks
          label="Before"
          nodes={nodes}
          places={getDependents(nodes, place)}
          onSelect={onSelect}
        />
      </dl>
    </section>
  );
}

interface Props {
  device: string;
  recalibrationId: string;
  nodes: RecalibrationNode[];
  place: number;
  onSelect: (place: number) => void;
}

/** The steps right before or after one, which lead to them. */
function NodeLinks({ label, nodes, places, onSelect }: NodeLinksProps) {
  if (places.length === 0) return null;

  return (
    <Fact label={label}>
      {places.map((place) => (
        <button
          key={place}
          type="button"
          onClick={() => onSelect(place)}
          className="rounded-sm text-left text-primary underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          {formatCalibrationName(nodes[place].name)}
        </button>
      ))}
    </Fact>
  );
}

interface NodeLinksProps {
  label: string;
  nodes: RecalibrationNode[];
  places: number[];
  onSelect: (place: number) => void;
}

/** Something about a step, with its label at the left. */
function Fact({ label, children }: FactProps) {
  return (
    <div className="grid grid-cols-[4rem_1fr] gap-3">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="flex flex-wrap gap-x-3 gap-y-1">{children}</dd>
    </div>
  );
}

interface FactProps {
  label: string;
  children: React.ReactNode;
}

/** Writes how many qubits or couplers were calibrated, as "4 of 5 qubits", or how many there are if it did not come to its end. */
function countElements({ element, elements, failed, ended_at }: RecalibrationNode) {
  if (elements.length === 0) return undefined;
  const word = elements.length === 1 ? element : `${element}s`;
  if (!ended_at) return `${elements.length} ${word}`;
  return `${elements.length - failed.length} of ${elements.length} ${word}`;
}

/** Writes how long a step took, or undefined if it has not ended. */
function getDuration({ started_at, ended_at }: RecalibrationNode) {
  if (!started_at || !ended_at) return undefined;
  return formatSeconds((Date.parse(ended_at) - Date.parse(started_at)) / 1000);
}
