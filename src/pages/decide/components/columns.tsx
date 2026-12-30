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
import type { Request } from "@/lib/api/requests";
import { formatWish } from "@/lib/wishes";

export const WAITING_COLUMNS: ColumnDef<Request>[] = [
  {
    id: "wish",
    accessorFn: formatWish,
    header: ({ column }) => <SortHeader label="Request" column={column} />,
    cell: ({ row }) => (
      <span className="font-medium">{formatWish(row.original)}</span>
    ),
  },
  {
    accessorKey: "email",
    header: ({ column }) => <SortHeader label="From" column={column} />,
  },
  {
    accessorKey: "created_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Asked" column={column} />,
    cell: ({ row }) => <RelativeTime time={row.original.created_at} />,
  },
];

export const DECIDED_COLUMNS: ColumnDef<Request>[] = [
  ...WAITING_COLUMNS,
  {
    accessorKey: "status",
    header: ({ column }) => <SortHeader label="State" column={column} />,
    cell: ({ row }) => <StatusBadge status={row.original.status} />,
  },
];
