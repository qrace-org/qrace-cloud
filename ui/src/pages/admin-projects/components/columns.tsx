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
import { ProjectName } from "@/components/project-name";
import { SortHeader } from "@/components/ui/data-table";
import { StatusBadge } from "@/components/ui/status-badge";
import { getProjectStatus, type Project } from "@/lib/api/projects";
import { formatSeconds } from "@/lib/time";
import { ProjectOwner } from "./project-owner";

/** A project, with the email of its owner. */
export type ProjectRow = Project & { owner: string; isOwnerDisabled: boolean };

export const COLUMNS: ColumnDef<ProjectRow>[] = [
  {
    accessorKey: "name",
    header: ({ column }) => <SortHeader label="Name" column={column} />,
    cell: ({ row }) => (
      <span className="font-medium">
        <ProjectName project={row.original} />
      </span>
    ),
  },
  {
    accessorKey: "owner",
    header: ({ column }) => <SortHeader label="Owner" column={column} />,
    cell: ({ row }) => <ProjectOwner project={row.original} />,
  },
  {
    accessorKey: "member_count",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Members" column={column} />,
  },
  {
    accessorKey: "qpu_seconds",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Time" column={column} />,
    cell: ({ row }) => formatSeconds(row.original.qpu_seconds),
  },
  {
    id: "pulses",
    accessorFn: getPulses,
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Pulses" column={column} />,
  },
  {
    id: "status",
    accessorFn: getProjectStatus,
    header: ({ column }) => <SortHeader label="Status" column={column} />,
    cell: ({ row }) => <StatusBadge status={getProjectStatus(row.original)} />,
  },
];

function getPulses({ is_pulse_allowed }: Project) {
  return is_pulse_allowed ? "Enabled" : "Disabled";
}
