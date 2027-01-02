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


import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { DetailItem } from "@/components/ui/detail-item";
import { RelativeTime } from "@/components/ui/relative-time";
import type { Calibration, Device } from "@/lib/api/devices";
import { EXPLANATIONS } from "@/lib/explanations";
import {
  calculateMedian,
  formatValue,
  PARAMETERS,
  type Parameter,
} from "./parameter-values";

const MEDIANS: [Parameter, info?: string][] = [
  ["t1_decoherence", EXPLANATIONS.T1],
  ["t2_decoherence", EXPLANATIONS.T2],
  ["readout_assignment_error"],
];

/** Says what a chip is, and how good its qubits are in the middle. */
export function DeviceSummary({ device, calibration }: Props) {
  const medians = MEDIANS.map(([parameter, info]) => ({
    label: PARAMETERS[parameter],
    info,
    median: calculateMedian(calibration?.qubits ?? [], parameter),
  })).filter(({ median }) => median);

  return (
    <Card>
      <CardHeader>
        <CardTitle>Details</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-6">
        <dl className="grid gap-3 text-sm">
          {!device.is_online && device.last_online && (
            <DetailItem label="Last online">
              <RelativeTime time={device.last_online} />
            </DetailItem>
          )}
          <DetailItem label="Queue">
            {device.waiting_jobs} {device.waiting_jobs === 1 ? "job" : "jobs"}
          </DetailItem>
          <DetailItem label="Type">
            {device.is_simulator ? "Simulator" : "Chip"}
          </DetailItem>
          {device.twin_of && (
            <DetailItem label="Twin of">{device.twin_of}</DetailItem>
          )}
          <DetailItem label="Qubits">{device.number_of_qubits}</DetailItem>
          <DetailItem label="Gates">{device.basis_gates.join(", ")}</DetailItem>
          <DetailItem label="Pulses" info={EXPLANATIONS.pulses}>
            {device.open_pulse ? "Enabled" : "Disabled"}
          </DetailItem>
          <DetailItem label="Version">{device.version}</DetailItem>
        </dl>
        {medians.length > 0 && (
          <section className="grid gap-3">
            <h4 className="text-sm font-medium">Median</h4>
            <dl className="grid gap-3 text-sm">
              {medians.map(({ label, info, median }) => (
                <DetailItem key={label} label={label} info={info}>
                  {formatValue(median!)}
                </DetailItem>
              ))}
            </dl>
          </section>
        )}
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
  /** Null if the chip was never calibrated. */
  calibration: Calibration | null;
}
