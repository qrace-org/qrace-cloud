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
import { StatusBadge } from "@/components/ui/status-badge";
import { type Device, getDeviceStatus } from "@/lib/api/devices";

export const CHIP_COLUMNS: ColumnDef<Device>[] = [
  {
    accessorKey: "name",
    header: "Name",
    cell: ({ row: { original } }) => (
      <Link
        to={`/chips/${encodeURIComponent(original.name)}`}
        className="font-medium underline-offset-4 hover:underline"
      >
        <ChipName name={original.name} twinOf={original.twin_of} />
      </Link>
    ),
  },
  { accessorKey: "number_of_qubits", header: "Qubits" },
  {
    accessorKey: "waiting_jobs",
    header: "Queue",
    cell: ({ row: { original } }) =>
      `${original.waiting_jobs} ${original.waiting_jobs === 1 ? "job" : "jobs"}`,
  },
  {
    id: "status",
    header: "Status",
    cell: ({ row }) => <StatusBadge status={getDeviceStatus(row.original)} />,
  },
];
