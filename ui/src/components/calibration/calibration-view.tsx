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

import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { ErrorText } from "@/components/ui/error-text";
import {
  getNodesQuery,
  type Recalibration,
  type RecalibrationNode,
} from "@/lib/api/calibrations";
import { formatCalibrationName } from "@/lib/calibration-names";
import { CalibrationGraph } from "./calibration-graph";
import { NodeCard } from "./node-card";

/** Shows a calibration as a graph of its steps, with the one that is chosen beside it. */
export function CalibrationView({ device, recalibration }: Props) {
  const [chosen, setChosen] = useState<number>();
  const cardRef = useRef<HTMLDivElement>(null);
  const { data: nodes, error } = useQuery(getNodesQuery(device, recalibration));
  // an answer that failed once hides none of what is there
  if (!nodes) return <ErrorText error={error} />;
  if (nodes.length === 0) {
    return <p className="text-sm text-muted-foreground">No steps</p>;
  }
  // until one is chosen, it follows the calibration
  const place = chosen ?? findNotable(nodes);

  function handleSelect(place: number) {
    setChosen(place);
    const card = cardRef.current;
    // the card may be below the graph
    const isInSight = !card || card.getBoundingClientRect().top < innerHeight / 2;
    if (!isInSight) card.scrollIntoView({ behavior: "smooth" });
  }

  return (
    <div className="grid gap-6 [container-type:inline-size]">
      {recalibration.status === "started" && <Progress nodes={nodes} />}
      <div className="grid grid-cols-1 gap-8 wide:grid-cols-2">
        <CalibrationGraph
          nodes={nodes}
          selected={place}
          onSelect={handleSelect}
        />
        {/* beside the graph, it stays in sight while that is scrolled. Below it, it is as high as the screen, so that it can be scrolled
            to the top before its results have come */}
        <div
          ref={cardRef}
          className="min-h-screen scroll-mt-20 border-t pt-6 wide:sticky wide:top-24 wide:min-h-0 wide:self-start wide:border-l wide:border-t-0 wide:pl-8 wide:pt-0"
        >
          <NodeCard
            device={device}
            recalibrationId={recalibration.id}
            nodes={nodes}
            place={place}
            onSelect={handleSelect}
          />
        </div>
      </div>
    </div>
  );
}

interface Props {
  device: string;
  recalibration: Recalibration;
}

/** Says at which step a calibration is, and how much of it is done. */
function Progress({ nodes }: { nodes: RecalibrationNode[] }) {
  const begun = nodes.filter(({ status }) => status !== "scheduled").length;
  const current = nodes.find(({ status }) => status === "started");
  const ended = current ? begun - 1 : begun;

  return (
    <div className="grid gap-2 text-sm">
      <p>
        Step {Math.max(begun, 1)} of {nodes.length}
        {current && (
          <>
            {" · "}
            <strong>{formatCalibrationName(current.name)}</strong>
          </>
        )}
      </p>
      <div
        role="progressbar"
        aria-label="Calibration"
        aria-valuenow={ended}
        aria-valuemax={nodes.length}
        className="h-2 overflow-hidden rounded-full bg-muted"
      >
        <div
          className="h-full bg-primary transition-all"
          style={{ width: `${(ended / nodes.length) * 100}%` }}
        />
      </div>
    </div>
  );
}

/** The node that runs, else the first that failed for something, else the last that ran. */
function findNotable(nodes: RecalibrationNode[]): number {
  const running = nodes.findIndex(({ status }) => status === "started");
  if (running >= 0) return running;
  const failed = nodes.findIndex((node) => node.failed.length > 0);
  if (failed >= 0) return failed;
  const finished = nodes.filter(({ status }) => status === "finished");
  return Math.max(nodes.indexOf(finished[finished.length - 1]), 0);
}
