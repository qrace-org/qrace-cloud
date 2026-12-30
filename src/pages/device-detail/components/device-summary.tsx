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
  type Parameter,
} from "./parameter-values";

const MEDIANS: [Parameter, label: string, explanation?: string][] = [
  ["t1_decoherence", "Median T1", EXPLANATIONS.T1],
  ["t2_decoherence", "Median T2", EXPLANATIONS.T2],
  ["readout_assignment_error", "Median readout error"],
];

/** Says what a chip is, and how good its qubits are in the middle. */
export function DeviceSummary({ device, calibration }: Props) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>About this chip</CardTitle>
      </CardHeader>
      <CardContent>
        <dl className="grid gap-3 text-sm">
          {!device.is_online && device.last_online && (
            <DetailItem label="Last online">
              <RelativeTime time={device.last_online} />
            </DetailItem>
          )}
          <DetailItem label="Type">
            {device.is_simulator ? "Simulator" : "Quantum chip"}
          </DetailItem>
          <DetailItem label="Qubits">{device.number_of_qubits}</DetailItem>
          <DetailItem label="Gates">{device.basis_gates.join(", ")}</DetailItem>
          <DetailItem
            label="Your own pulses"
            explanation={EXPLANATIONS.pulses}
          >
            {device.open_pulse ? "Allowed" : "Not allowed"}
          </DetailItem>
          <DetailItem label="Version">{device.version}</DetailItem>
          {MEDIANS.map(([parameter, label, explanation]) => {
            const median = calculateMedian(calibration?.qubits ?? [], parameter);
            return (
              median && (
                <DetailItem
                  key={parameter}
                  label={label}
                  explanation={explanation}
                >
                  {formatValue(median)}
                </DetailItem>
              )
            );
          })}
        </dl>
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
  /** Null if the chip was never calibrated. */
  calibration: Calibration | null;
}
