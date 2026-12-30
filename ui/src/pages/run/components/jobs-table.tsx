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
import type { ColumnDef } from "@tanstack/react-table";
import { Link } from "react-router-dom";
import { DataTable, SortHeader } from "@/components/ui/data-table";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getJobName, getJobsQuery, type Job } from "@/lib/api/jobs";
import { formatSeconds } from "@/lib/time";

const COLUMNS: ColumnDef<Job>[] = [
  {
    id: "name",
    accessorFn: getJobName,
    header: ({ column }) => <SortHeader label="Name" column={column} />,
    cell: ({ row }) => (
      <Link
        to={{ search: `?job=${row.original.job_id}` }}
        className="font-medium underline-offset-4 hover:underline"
      >
        {getJobName(row.original)}
      </Link>
    ),
  },
  {
    accessorKey: "device",
    header: ({ column }) => <SortHeader label="Chip" column={column} />,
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

/** Lists one's jobs for a project, the newest first. */
export function JobsTable({ projectId }: Props) {
  const { data: jobs } = useSuspenseQuery(getJobsQuery(projectId));

  return (
    <section className="grid grid-cols-1 gap-3">
      <h2 className="text-xl font-semibold tracking-tight">Jobs</h2>
      <DataTable
        columns={COLUMNS}
        data={jobs}
        searchLabel="Search jobs"
        emptyText="No jobs"
        options={{ getRowId: ({ job_id }) => job_id }}
      />
    </section>
  );
}

interface Props {
  projectId: string;
}
