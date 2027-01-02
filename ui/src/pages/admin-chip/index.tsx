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
import { getDeviceQuery, getDeviceStatus } from "@/lib/api/devices";
import { CalibrationCard } from "./components/calibration-card";
import { DetailsCard } from "./components/details-card";
import { HistoryCard } from "./components/history-card";
import { ScheduleCard } from "./components/schedule-card";
import { SwitchButton } from "./components/switch-button";

/** Shows a chip to administrators, who switch it on and off and have it calibrated. */
export function AdminChipPage() {
  const { name = "" } = useParams();
  const { data: device } = useSuspenseQuery(getDeviceQuery(name));

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <header className="flex flex-wrap items-center gap-3">
        <h1 className="text-3xl font-semibold tracking-tight">{device.name}</h1>
        {device.twin_of && <TwinBadge />}
        <StatusBadge status={getDeviceStatus(device)} />
        <div className="ml-auto flex flex-wrap items-center gap-3">
          <SwitchButton device={device} />
        </div>
      </header>
      <CalibrationCard device={device} />
      <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-[3fr_1fr]">
        <div className="grid min-w-0 grid-cols-1 gap-6">
          <ScheduleCard device={device} />
          <HistoryCard device={device} />
        </div>
        <DetailsCard device={device} />
      </div>
    </main>
  );
}
