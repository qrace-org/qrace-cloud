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

import { useParentSize } from "@visx/responsive";
import type { RecalibrationNode } from "@/lib/api/calibrations";
import { formatCalibrationName } from "@/lib/calibration-names";
import { cn } from "@/lib/utils";
import { type Status, StatusIcon } from "@/components/ui/status-badge";
import { getLayout, type Position } from "./graph-layout";
import { countCalibrated, getNodeStatus } from "./node-status";

const NODE_HEIGHT = 40;
const MIN_NODE_WIDTH = 128;
const MAX_NODE_WIDTH = 240;
// from this width on, a node says how many qubits it calibrated
const COUNT_WIDTH = 176;
const GAP = { x: 12, y: 18 };
// room for the outline of the node that is chosen, which is `p-1`
const PADDING = 4;
const NEUTRAL_BOX = "bg-card text-muted-foreground";
const BOXES: Partial<Record<Status, string>> = {
  successful: "border-success/40 bg-success/10",
  executing: "border-primary bg-card ring-4 ring-primary/15",
  "partly failed": "border-signal/60 bg-card",
  failed: "border-destructive bg-destructive/15 text-destructive",
  cancelled: "border-dashed bg-card text-muted-foreground",
  skipped: "border-dashed bg-card text-muted-foreground",
};

/** Draws the steps of a calibration, each below those that it depends on. */
export function CalibrationGraph({ nodes, selected, onSelect }: Props) {
  const { parentRef, width: parentWidth } = useParentSize();
  const { positions, rowSizes } = getLayout(nodes);
  const height = getLength(rowSizes.length, NODE_HEIGHT, GAP.y);
  const widths = rowSizes.map((size) =>
    getNodeWidth(parentWidth - 2 * PADDING, size),
  );
  const width = Math.max(
    ...rowSizes.map((size, row) => getLength(size, widths[row], GAP.x)),
  );
  const boxes = positions.map((position) =>
    getBox(position, rowSizes[position.row], widths[position.row], width),
  );
  const statuses = nodes.map(getNodeStatus);

  return (
    <div className="grid grid-cols-1 content-start gap-4">
      <div ref={parentRef} className="overflow-x-auto p-1">
        <div className="relative mx-auto" style={{ width, height }}>
          <svg
            width={width}
            height={height}
            className="absolute inset-0"
            aria-hidden
          >
            {nodes.flatMap(({ depends_on, started_at }, index) =>
              depends_on.map((place) => (
                <path
                  key={`${place}-${index}`}
                  d={getEdge(boxes[place], boxes[index])}
                  className={cn(
                    "fill-none stroke-[1.5]",
                    started_at ? "stroke-success/60" : "stroke-border",
                  )}
                />
              )),
            )}
          </svg>
          {/* the order of the calibration, for those who go through it with the keyboard */}
          <ol>
            {nodes.map((node, index) => (
              <li
                key={index}
                className="absolute"
                style={{
                  width: boxes[index].width,
                  height: NODE_HEIGHT,
                  left: boxes[index].x,
                  top: boxes[index].y,
                }}
              >
                <NodeButton
                  node={node}
                  status={statuses[index]}
                  isWide={boxes[index].width >= COUNT_WIDTH}
                  isSelected={index === selected}
                  onClick={() => onSelect(index)}
                />
              </li>
            ))}
          </ol>
        </div>
      </div>
      <Legend statuses={statuses} />
    </div>
  );
}

interface Props {
  nodes: RecalibrationNode[];
  /** The place of the node that is shown beside the graph. */
  selected?: number;
  onSelect: (place: number) => void;
}

/** A step in the graph, which one chooses to see more of it. */
function NodeButton({
  node,
  status,
  isWide,
  isSelected,
  onClick,
}: NodeButtonProps) {
  return (
    <button
      type="button"
      aria-pressed={isSelected}
      onClick={onClick}
      className={cn(
        "flex h-full w-full items-center gap-2 rounded-md border px-2.5 text-left text-xs font-medium transition-shadow hover:shadow-card focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        BOXES[status] ?? NEUTRAL_BOX,
        isSelected && "outline outline-2 outline-offset-1 outline-primary",
      )}
    >
      <StatusIcon status={status} className="h-3.5 w-3.5 shrink-0" />
      <span className="line-clamp-2 min-w-0 flex-1 leading-tight">
        {formatCalibrationName(node.name)}
      </span>
      <span className="sr-only">{status}</span>
      {isWide && (
        <span className="tabular-nums text-muted-foreground">
          {countCalibrated(node)}
        </span>
      )}
    </button>
  );
}

interface NodeButtonProps {
  node: RecalibrationNode;
  status: Status;
  /** Whether there is room for more than its name. */
  isWide: boolean;
  isSelected: boolean;
  onClick: () => void;
}

/** Says what the icons mean, of those that are there. */
function Legend({ statuses }: { statuses: Status[] }) {
  return (
    <ul className="flex flex-wrap justify-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
      {[...new Set(statuses)].map((status) => (
        <li key={status} className="flex items-center gap-1.5">
          <StatusIcon status={status} className="h-3 w-3" />
          <span className="inline-block first-letter:uppercase">{status}</span>
        </li>
      ))}
    </ul>
  );
}

interface Box {
  x: number;
  y: number;
  width: number;
}

/** As wide as the names need, or narrower where a row has no room for that, as on a phone. */
function getNodeWidth(parentWidth: number, rowSize: number): number {
  const width = (parentWidth - GAP.x * (rowSize - 1)) / rowSize;
  return Math.min(Math.max(width, MIN_NODE_WIDTH), MAX_NODE_WIDTH);
}

/** Where a node is drawn. Each row is in the middle. */
function getBox(
  { row, column }: Position,
  rowSize: number,
  nodeWidth: number,
  width: number,
): Box {
  const rowWidth = getLength(rowSize, nodeWidth, GAP.x);
  return {
    x: (width - rowWidth) / 2 + column * (nodeWidth + GAP.x),
    y: row * (NODE_HEIGHT + GAP.y),
    width: nodeWidth,
  };
}

/** The length of some boxes in a line, with a gap between each two. */
function getLength(count: number, size: number, gap: number): number {
  return count * (size + gap) - gap;
}

/** A line from the lower side of a node to the upper side of another, which bends right above it. */
function getEdge(from: Box, to: Box): string {
  const start = { x: from.x + from.width / 2, y: from.y + NODE_HEIGHT };
  const end = { x: to.x + to.width / 2, y: to.y };
  const bend = end.y - GAP.y;
  const middle = end.y - GAP.y / 2;
  return `M ${start.x} ${start.y} V ${bend} C ${start.x} ${middle}, ${end.x} ${middle}, ${end.x} ${end.y}`;
}
