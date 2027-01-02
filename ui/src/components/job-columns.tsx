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
import { JobLock } from "@/components/job-lock";
import { SortHeader } from "@/components/ui/data-table";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getJobName, type Job } from "@/lib/api/jobs";
import { formatSeconds } from "@/lib/time";

/** The columns of a list of jobs, whose names lead to what they measured. */
export const JOB_COLUMNS: ColumnDef<Job>[] = [
  {
    id: "name",
    accessorFn: getJobName,
    header: ({ column }) => <SortHeader label="Name" column={column} />,
    cell: ({ row }) => (
      <>
        <Link
          to={`/run?job=${row.original.job_id}`}
          className="font-medium underline-offset-4 hover:underline"
        >
          {getJobName(row.original)}
        </Link>
        <JobLock job={row.original} />
      </>
    ),
  },
  {
    accessorKey: "device",
    header: ({ column }) => <SortHeader label="Chip" column={column} />,
    cell: ({ row: { original } }) => (
      <ChipName name={original.device} twinOf={original.twin_of ?? null} />
    ),
  },
  {
    accessorKey: "shots",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Shots" column={column} />,
  },
  {
    accessorKey: "qpu_seconds",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Time" column={column} />,
    cell: ({ row: { original } }) =>
      original.qpu_seconds == null ? "" : formatSeconds(original.qpu_seconds),
  },
  {
    accessorKey: "created_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Created" column={column} />,
    cell: ({ row }) => <RelativeTime time={row.original.created_at} />,
  },
  {
    accessorKey: "status",
    header: ({ column }) => <SortHeader label="Status" column={column} />,
    cell: ({ row }) => <StatusBadge status={row.original.status} />,
  },
];
