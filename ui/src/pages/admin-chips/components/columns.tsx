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

import type { ColumnDef } from "@tanstack/react-table";
import { Link } from "react-router-dom";
import { ChipName } from "@/components/chip-name";
import { SortHeader } from "@/components/ui/data-table";
import { RunnerVersion } from "@/components/ui/runner-version";
import { StatusBadge } from "@/components/ui/status-badge";
import { type Device, getDeviceStatus } from "@/lib/api/devices";
import { CalibratedTime } from "./calibrated-time";

export const COLUMNS: ColumnDef<Device>[] = [
  {
    accessorKey: "name",
    header: ({ column }) => <SortHeader label="Name" column={column} />,
    cell: ({ row: { original } }) => (
      <Link
        to={`/admin/chips/${encodeURIComponent(original.name)}`}
        className="rounded-sm font-medium underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <ChipName name={original.name} twinOf={original.twin_of} />
      </Link>
    ),
  },
  {
    accessorKey: "number_of_qubits",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Qubits" column={column} />,
  },
  {
    accessorKey: "waiting_jobs",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Queue" column={column} />,
    cell: ({ row: { original } }) =>
      `${original.waiting_jobs} ${original.waiting_jobs === 1 ? "job" : "jobs"}`,
  },
  {
    id: "calibrated",
    header: "Calibrated",
    cell: ({ row }) => <CalibratedTime device={row.original.name} />,
  },
  {
    accessorKey: "runner_version",
    header: ({ column }) => <SortHeader label="Runner" column={column} />,
    cell: ({ row }) => <RunnerVersion version={row.original.runner_version} />,
  },
  {
    id: "status",
    accessorFn: getDeviceStatus,
    header: ({ column }) => <SortHeader label="Status" column={column} />,
    cell: ({ row }) => <StatusBadge status={getDeviceStatus(row.original)} />,
  },
];
