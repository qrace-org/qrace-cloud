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
import { getUserStatus, type User } from "@/lib/api/users";

export const COLUMNS: ColumnDef<User>[] = [
  {
    accessorKey: "email",
    header: ({ column }) => <SortHeader label="Email" column={column} />,
    cell: ({ row }) => (
      <span className="font-medium">{row.original.email}</span>
    ),
  },
  {
    id: "role",
    accessorFn: ({ is_admin }) => (is_admin ? "Administrator" : "User"),
    header: ({ column }) => <SortHeader label="Role" column={column} />,
  },
  {
    accessorKey: "created_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Joined" column={column} />,
    cell: ({ row }) => <RelativeTime time={row.original.created_at} />,
  },
  {
    accessorKey: "last_active_at",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Last active" column={column} />,
    cell: ({ row }) => <RelativeTime time={row.original.last_active_at} />,
  },
  {
    id: "status",
    accessorFn: getUserStatus,
    header: ({ column }) => <SortHeader label="Status" column={column} />,
    cell: ({ row }) => <StatusBadge status={getUserStatus(row.original)} />,
  },
];
