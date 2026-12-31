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
import { SortHeader } from "@/components/ui/data-table";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getAnnouncementStatus, type Notice } from "@/lib/api/notices";
import { SeverityLabel } from "./severity-label";

/** An announcement, with "Everyone" or the email of the one it is for. */
export type AnnouncementRow = Notice & { audience: string };

export const COLUMNS: ColumnDef<AnnouncementRow>[] = [
  {
    accessorKey: "title",
    header: ({ column }) => <SortHeader label="Title" column={column} />,
    cell: ({ row }) => (
      <span className="font-medium">{row.original.title}</span>
    ),
  },
  {
    accessorKey: "severity",
    header: ({ column }) => <SortHeader label="Severity" column={column} />,
    cell: ({ row }) => <SeverityLabel severity={row.original.severity} />,
  },
  {
    accessorKey: "audience",
    header: ({ column }) => <SortHeader label="Audience" column={column} />,
  },
  {
    accessorKey: "starts_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Start" column={column} />,
    cell: ({ row }) => <RelativeTime time={row.original.starts_at} />,
  },
  {
    accessorKey: "ends_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="End" column={column} />,
    cell: ({ row: { original } }) =>
      original.ends_at ? <RelativeTime time={original.ends_at} /> : "–",
  },
  {
    id: "status",
    accessorFn: getAnnouncementStatus,
    header: ({ column }) => <SortHeader label="Status" column={column} />,
    cell: ({ row }) => (
      <StatusBadge status={getAnnouncementStatus(row.original)} />
    ),
  },
];
