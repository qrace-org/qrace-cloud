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


import { useSuspenseQuery } from "@tanstack/react-query";
import { useParams } from "react-router-dom";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  getCalibrationQuery,
  getDeviceQuery,
  getDeviceStatus,
} from "@/lib/api/devices";
import { CalibrationCard } from "./components/calibration-card";
import { orderQubits } from "./components/calibration-values";
import { DeviceSummary } from "./components/device-summary";
import { NextBookings } from "./components/next-bookings";

/** Shows a chip: its state, its qubits and what its last calibration found of them, and who has it next. */
export function DeviceDetailPage() {
  const { name = "" } = useParams();
  const { data: device } = useSuspenseQuery(getDeviceQuery(name));
  const { data: measured } = useSuspenseQuery(getCalibrationQuery(name));
  const calibration = measured && {
    ...measured,
    qubits: orderQubits(device, measured.qubits),
  };

  return (
    <main className="grid gap-6 p-4 sm:p-7">
      <header>
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-3xl font-semibold tracking-tight">
            {device.name}
          </h1>
          <StatusBadge status={getDeviceStatus(device)} />
        </div>
        {device.description && (
          <p className="mt-2 text-sm text-muted-foreground [overflow-wrap:anywhere]">
            {device.description}
          </p>
        )}
      </header>
      <div className="grid items-start gap-6 xl:grid-cols-[3fr_1fr]">
        <CalibrationCard device={device} calibration={calibration} />
        <div className="grid gap-6">
          <DeviceSummary device={device} calibration={calibration} />
          <NextBookings device={device} />
        </div>
      </div>
    </main>
  );
}
