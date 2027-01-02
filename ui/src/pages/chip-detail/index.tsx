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
import { TwinBadge } from "@/components/ui/twin-badge";
import { meQuery } from "@/lib/api/auth";
import {
  getCalibrationQuery,
  getDeviceQuery,
  getDeviceStatus,
} from "@/lib/api/devices";
import { DeleteChipButton } from "./components/delete-chip-button";
import { DeviceSummary } from "./components/device-summary";
import { NewTokenPanel } from "./components/new-token-panel";
import { NextBookings } from "./components/next-bookings";
import { orderQubits } from "./components/parameter-values";
import { ParametersCard } from "./components/parameters-card";

/** Shows a chip: its state, its qubits and their parameters, and who has it next. Administrators move and delete it. */
export function ChipDetailPage() {
  const { name = "" } = useParams();
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: device } = useSuspenseQuery(getDeviceQuery(name));
  const { data: measured } = useSuspenseQuery(getCalibrationQuery(name));
  const calibration = measured && {
    ...measured,
    qubits: orderQubits(device, measured.qubits),
  };

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <header>
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-3xl font-semibold tracking-tight">
            {device.name}
          </h1>
          {device.twin_of && <TwinBadge />}
          <StatusBadge status={getDeviceStatus(device)} />
          {me.is_admin && (
            <div className="ml-auto flex gap-2">
              <NewTokenPanel device={device} />
              <DeleteChipButton name={device.name} />
            </div>
          )}
        </div>
        {device.description && (
          <p className="mt-2 text-sm text-muted-foreground [overflow-wrap:anywhere]">
            {device.description}
          </p>
        )}
      </header>
      <div className="grid items-start gap-6 xl:grid-cols-[3fr_1fr]">
        <ParametersCard device={device} calibration={calibration} />
        <div className="grid gap-6">
          <DeviceSummary device={device} calibration={calibration} />
          <NextBookings device={device} />
        </div>
      </div>
    </main>
  );
}
