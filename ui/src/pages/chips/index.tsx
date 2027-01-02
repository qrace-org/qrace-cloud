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
import { Cpu } from "lucide-react";
import { Link } from "react-router-dom";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { TwinBadge } from "@/components/ui/twin-badge";
import { meQuery } from "@/lib/api/auth";
import {
  type Device,
  devicesQuery,
  getDeviceStatus,
} from "@/lib/api/devices";
import { NewChipPanel } from "./components/new-chip-panel";

/** Lists the chips of the cloud, and whether they take jobs. Administrators add others. */
export function ChipsPage() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: devices } = useSuspenseQuery(devicesQuery);

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Chips">
        {me.is_admin && <NewChipPanel />}
      </PageHeader>
      {devices.length === 0 && (
        <p className="text-sm text-muted-foreground">No chips</p>
      )}
      <ul className="grid auto-rows-fr gap-4 sm:grid-cols-2 lg:grid-cols-3 2xl:grid-cols-4">
        {devices.map((device) => (
          <li key={device.name}>
            <DeviceCard device={device} />
          </li>
        ))}
      </ul>
    </main>
  );
}

function DeviceCard({ device }: { device: Device }) {
  return (
    <Link
      to={`/chips/${encodeURIComponent(device.name)}`}
      className="group block h-full rounded-xl"
    >
      <Card className="flex h-full flex-col text-sm transition-all duration-300 group-hover:-translate-y-1 group-hover:border-primary/30 group-hover:shadow-device-hover">
        <CardHeader className="gap-4">
          <span className="grid h-10 w-10 place-items-center rounded-xl bg-accent text-accent-foreground">
            <Cpu className="h-5 w-5" />
          </span>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle className="text-xl">{device.name}</CardTitle>
            <StatusBadge status={getDeviceStatus(device)} />
          </div>
        </CardHeader>
        <CardContent className="grid gap-2 text-muted-foreground">
          {device.description && (
            <p className="[overflow-wrap:anywhere]">{device.description}</p>
          )}
          {!device.is_online && device.last_online && (
            <p>
              Last online <RelativeTime time={device.last_online} isInText />
            </p>
          )}
        </CardContent>
        <CardFooter className="mt-auto justify-between border-t py-4">
          <span>
            <strong className="font-display text-2xl font-semibold">
              {device.number_of_qubits}
            </strong>{" "}
            <span className="text-muted-foreground">
              {device.number_of_qubits === 1 ? "qubit" : "qubits"}
            </span>
          </span>
          {device.twin_of ? (
            <TwinBadge />
          ) : (
            device.is_simulator && (
              <span className="text-muted-foreground">Simulator</span>
            )
          )}
        </CardFooter>
      </Card>
    </Link>
  );
}
