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

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { IqChart } from "@/components/charts/iq-chart";
import { TraceChart } from "@/components/charts/trace-chart";
import { ErrorText } from "@/components/ui/error-text";
import { Label } from "@/components/ui/label";
import { SelectInput } from "@/components/ui/select-input";
import type { JobResult } from "@/lib/api/jobs";
import {
  getMeasurementsQuery,
  getSignalQuery,
  type Measurement,
} from "@/lib/api/measurements";
import { groupShots } from "./group-shots";

/** Draws what a job measured before outcomes were made of it, one measurement at a time. */
export function RawView({ jobId, result }: Props) {
  const { data: measurements, error } = useQuery(getMeasurementsQuery(jobId));
  const [name, setName] = useState<string>();
  if (!measurements) return <RawStatus error={error} />;
  const measurement =
    measurements.find((measurement) => measurement.name === name) ??
    measurements[0];
  if (!measurement) {
    return <p className="text-muted-foreground">No measurements</p>;
  }

  return (
    <div className="grid grid-cols-1 gap-4">
      {measurements.length > 1 && (
        <div className="grid gap-2">
          <Label htmlFor="measurement">Measurement</Label>
          <SelectInput
            id="measurement"
            value={measurement.name}
            onChange={setName}
            options={measurements.map((measurement) => ({
              value: measurement.name,
              text: describeMeasurement(measurement),
            }))}
          />
        </div>
      )}
      <SignalChart
        jobId={jobId}
        result={result}
        measurement={measurement}
        measurements={measurements}
      />
    </div>
  );
}

interface Props {
  jobId: string;
  result: JobResult;
}

/** Draws a measurement: points in the plane, or lines if it is over time. */
function SignalChart({
  jobId,
  result,
  measurement,
  measurements,
}: SignalChartProps) {
  const query = getSignalQuery(jobId, measurement.name);
  const { data: signal, error } = useQuery(query);
  if (!signal) return <RawStatus error={error} />;
  const label = describeMeasurement(measurement);
  const isThinnedOut = signal.stride > 1;

  return (
    <div className="grid grid-cols-1 gap-2">
      {signal.step ? (
        <TraceChart
          series={[
            { name: "I", values: signal.i },
            { name: "Q", values: signal.q },
          ]}
          step={signal.step * signal.stride}
          label={label}
        />
      ) : (
        <IqChart
          groups={groupShots(signal, measurement, measurements, result)}
          label={label}
        />
      )}
      {isThinnedOut && (
        <p className="text-xs text-muted-foreground">
          {signal.i.length.toLocaleString("en")} of{" "}
          {signal.count.toLocaleString("en")} shots
        </p>
      )}
    </div>
  );
}

interface SignalChartProps extends Props {
  measurement: Measurement;
  /** All of the job. */
  measurements: Measurement[];
}

/** Says that the file is on its way, which may take a while, or why it does not come. */
function RawStatus({ error }: { error: Error | null }) {
  if (error) return <ErrorText error={error} />;
  return (
    <p role="status" className="text-muted-foreground">
      Loading
    </p>
  );
}

function describeMeasurement(measurement: Measurement): string {
  const { circuit, qubit, clbit } = measurement;
  return `${circuit} · ${qubit} → bit ${clbit}`;
}
