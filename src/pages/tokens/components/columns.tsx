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
import { getTokenStatus, type Token } from "@/lib/api/tokens";
import { formatDay } from "@/lib/time";

/** A token, with the name of its project. */
export type TokenRow = Token & { project: string };

export const COLUMNS: ColumnDef<TokenRow>[] = [
  {
    accessorKey: "title",
    header: ({ column }) => <SortHeader label="Title" column={column} />,
    cell: ({ row }) => <span className="font-medium">{row.original.title}</span>,
  },
  {
    accessorKey: "project",
    header: ({ column }) => <SortHeader label="Project" column={column} />,
  },
  {
    accessorKey: "created_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Created" column={column} />,
    cell: ({ row }) => <RelativeTime time={row.original.created_at} />,
  },
  {
    accessorKey: "expires_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Expires" column={column} />,
    cell: ({ row }) => formatDay(row.original.expires_at),
  },
  {
    id: "status",
    accessorFn: getTokenStatus,
    header: ({ column }) => <SortHeader label="State" column={column} />,
    cell: ({ row }) => <StatusBadge status={getTokenStatus(row.original)} />,
  },
];
