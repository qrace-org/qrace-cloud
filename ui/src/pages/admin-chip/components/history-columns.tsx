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
import { SortHeader } from "@/components/ui/data-table";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  getRecalibrationDuration,
  getRecalibrationStatus,
  isWaiting,
  type Recalibration,
} from "@/lib/api/calibrations";
import { formatSeconds } from "@/lib/time";
import { CancelButton } from "@/components/calibration/cancel-button";

/** A calibration, with the name that people know it by, and its chip. */
export type HistoryRow = Recalibration & { name: string; device: string };

export const HISTORY_COLUMNS: ColumnDef<HistoryRow>[] = [
  {
    accessorKey: "name",
    header: ({ column }) => <SortHeader label="Name" column={column} />,
    cell: ({ row: { original } }) =>
      original.started_at ? (
        <Link
          to={`/admin/chips/${encodeURIComponent(original.device)}/calibrations/${original.id}`}
          className="rounded-sm font-medium underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          {original.name}
        </Link>
      ) : (
        <span className="font-medium">{original.name}</span>
      ),
  },
  {
    accessorKey: "started_at",
    header: ({ column }) => <SortHeader label="Started" column={column} />,
    cell: ({ row: { original } }) =>
      original.started_at ? <RelativeTime time={original.started_at} /> : "–",
  },
  {
    id: "duration",
    accessorFn: getRecalibrationDuration,
    header: ({ column }) => <SortHeader label="Duration" column={column} />,
    cell: ({ row }) => {
      const duration = getRecalibrationDuration(row.original);
      return duration === undefined ? "–" : formatSeconds(duration);
    },
  },
  {
    id: "status",
    accessorFn: getRecalibrationStatus,
    header: ({ column }) => <SortHeader label="Status" column={column} />,
    cell: ({ row: { original } }) => (
      <span className="flex flex-wrap items-center gap-2">
        <StatusBadge status={getRecalibrationStatus(original)} />
        {original.status === "failed" && original.error && (
          <span className="text-destructive [overflow-wrap:anywhere]">
            {original.error}
          </span>
        )}
      </span>
    ),
  },
  {
    id: "actions",
    header: () => <span className="sr-only">Actions</span>,
    cell: ({ row: { original } }) =>
      (original.status === "started" || isWaiting(original)) && (
        <CancelButton recalibration={original} />
      ),
  },
];
