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
import { useState } from "react";
import { ErrorText } from "@/components/ui/error-text";
import { StatusIcon } from "@/components/ui/status-badge";
import {
  getResultsQuery,
  type RecalibrationNode,
  type RecalibrationResult,
} from "@/lib/api/calibrations";
import { IqChart } from "@/components/charts/iq-chart";
import { formatCalibrationName } from "@/lib/calibration-names";
import { formatMeasured } from "@/lib/units";
import { cn } from "@/lib/utils";
import { SweepChart } from "./sweep-chart";

type FoundValue = RecalibrationResult["values"][number];

/** Shows what a step found of a qubit or a coupler, which one chooses. */
export function NodeResults({ device, recalibrationId, node, place }: Props) {
  const [chosen, setChosen] = useState<string>();
  const { data: results = [], error } = useQuery(
    getResultsQuery(device, recalibrationId, place),
  );
  const result =
    results.find(({ element }) => element === chosen) ??
    results.find((one) => one.error) ??
    results[0];
  if (!result) return <ErrorText error={error} />;

  return (
    <section className="grid grid-cols-1 gap-4">
      <div
        role="group"
        aria-label={node.element === "qubit" ? "Qubit" : "Coupler"}
        className="flex flex-wrap gap-1.5"
      >
        {results.map((one) => (
          <ElementButton
            key={one.element}
            result={one}
            isChosen={one === result}
            onClick={() => setChosen(one.element)}
          />
        ))}
      </div>
      {result.error && (
        <p className="text-sm text-destructive [overflow-wrap:anywhere]">
          {result.error}
        </p>
      )}
      {result.sweep && (
        <SweepChart
          sweep={result.sweep}
          found={findOnSweep(result)}
          label={`${formatCalibrationName(node.name)} of ${result.element}`}
        />
      )}
      {result.shots && (
        <IqChart
          groups={result.shots.states.map(({ state, points }) => ({
            name: `State ${state}`,
            points,
          }))}
          boundaries={result.shots.boundaries}
          label={`Single shots of ${result.element}`}
        />
      )}
      <ValueList values={result.values} />
    </section>
  );
}

interface Props {
  device: string;
  recalibrationId: string;
  node: RecalibrationNode;
  /** Where the node is in its calibration. */
  place: number;
}

/** A qubit or a coupler, which one chooses to see what was found of it. */
function ElementButton({ result, isChosen, onClick }: ElementButtonProps) {
  return (
    <button
      type="button"
      aria-pressed={isChosen}
      onClick={onClick}
      className={cn(
        "flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs font-medium hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        isChosen && "border-primary bg-muted",
      )}
    >
      <StatusIcon
        status={result.error ? "failed" : "successful"}
        className="h-3 w-3"
      />
      {result.element}
      {result.error && <span className="sr-only">Failed</span>}
    </button>
  );
}

interface ElementButtonProps {
  result: RecalibrationResult;
  isChosen: boolean;
  onClick: () => void;
}

/** Lists the values that a step found. Those that the chip keeps come first. */
function ValueList({ values }: { values: FoundValue[] }) {
  if (values.length === 0) return null;
  const kept = values.filter(({ stored_as }) => stored_as);
  const others = values.filter(({ stored_as }) => !stored_as);

  return (
    <dl className="grid gap-2 border-t pt-4 text-sm">
      {[...kept, ...others].map(({ name, value, error, unit, stored_as }) => (
        <div key={name} className="flex flex-wrap justify-between gap-x-4">
          <dt className="text-muted-foreground">
            {formatCalibrationName(name)}
          </dt>
          <dd className={cn("tabular-nums", stored_as && "font-semibold")}>
            {formatMeasured(value, error, unit)}
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** The value that was found, where it is one of what was swept. */
function findOnSweep({ values, sweep }: RecalibrationResult) {
  // numbers without a unit are alike only where pulses are swept: an error is none of them
  if (!sweep || !(sweep.unit || sweep.name.startsWith("mw_"))) return undefined;
  const first = Math.min(...sweep.points);
  const last = Math.max(...sweep.points);
  return values.find(
    ({ stored_as, unit, value }) =>
      stored_as && unit === sweep.unit && value >= first && value <= last,
  )?.value;
}
