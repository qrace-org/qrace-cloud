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
import { ArrowUpRight, Cpu } from "lucide-react";
import { Link } from "react-router-dom";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  type Device,
  devicesQuery,
  getDeviceStatus,
} from "@/lib/api/devices";

/** Lists the chips of the cloud, and whether they take jobs. */
export function DevicesPage() {
  const { data: devices } = useSuspenseQuery(devicesQuery);

  return (
    <main className="grid gap-6 p-4 sm:p-7">
      <header>
        <h1 className="text-3xl font-semibold tracking-tight">Chips</h1>
        <p className="mt-2 text-sm text-muted-foreground">
          Choose a chip to see its calibration and when it is booked.
        </p>
      </header>
      {devices.length === 0 && (
        <p>There are no chips yet. Whoever runs this cloud has to add one.</p>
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
      to={`/devices/${encodeURIComponent(device.name)}`}
      className="group block h-full rounded-xl"
    >
      <Card className="flex h-full flex-col text-sm transition-all duration-300 group-hover:-translate-y-1 group-hover:border-primary/30 group-hover:shadow-device-hover">
        <CardHeader className="gap-4">
          <div className="flex items-start justify-between">
            <span className="grid h-10 w-10 place-items-center rounded-xl bg-accent text-accent-foreground">
              <Cpu className="h-5 w-5" />
            </span>
            <ArrowUpRight className="h-4 w-4 text-muted-foreground transition-transform group-hover:-translate-y-0.5 group-hover:translate-x-0.5 group-hover:text-primary" />
          </div>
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
              Last online <RelativeTime time={device.last_online} />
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
          {device.is_simulator && (
            <span className="text-muted-foreground">Simulator</span>
          )}
        </CardFooter>
      </Card>
    </Link>
  );
}
