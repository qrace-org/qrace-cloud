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
import { ChipName } from "@/components/chip-name";
import { SortHeader } from "@/components/ui/data-table";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getRequestStatus, type Request } from "@/lib/api/requests";
import { formatAmount, getChip, WISHES } from "@/lib/wishes";

/** What a list of requests shows of each before who made it. */
export const WISH_COLUMNS: ColumnDef<Request>[] = [
  {
    id: "type",
    accessorFn: ({ wish }) => WISHES[wish.kind],
    header: ({ column }) => <SortHeader label="Type" column={column} />,
    cell: ({ row: { original } }) => (
      <span className="font-medium">
        {WISHES[original.wish.kind]}
        <span className="sr-only"> for {getChip(original) ?? original.project_name}</span>
      </span>
    ),
  },
  {
    accessorKey: "project_name",
    header: ({ column }) => <SortHeader label="Project" column={column} />,
    cell: ({ row }) => row.original.project_name || "–",
  },
  {
    id: "chip",
    accessorFn: getChip,
    sortUndefined: "last",
    header: ({ column }) => <SortHeader label="Chip" column={column} />,
    cell: ({ row }) => {
      const chip = getChip(row.original);
      return chip ? <ChipName name={chip} twinOf={row.original.twin_of ?? null} /> : "–";
    },
  },
  {
    id: "amount",
    accessorFn: getAmount,
    sortUndefined: "last",
    enableGlobalFilter: false,
    header: ({ column }) => <SortHeader label="Amount" column={column} />,
    cell: ({ row }) => formatAmount(row.original) ?? "–",
  },
];

export const CREATED_COLUMN: ColumnDef<Request> = {
  accessorKey: "created_at",
  enableGlobalFilter: false,
  header: ({ column }) => <SortHeader label="Created" column={column} />,
  cell: ({ row }) => <RelativeTime time={row.original.created_at} />,
};

export const STATUS_COLUMN: ColumnDef<Request> = {
  id: "status",
  accessorFn: getRequestStatus,
  header: ({ column }) => <SortHeader label="Status" column={column} />,
  cell: ({ row }) => <StatusBadge status={getRequestStatus(row.original)} />,
};

/** What is asked for as a number, to sort by. */
function getAmount({ wish }: Request): number | undefined {
  if ("qpu_seconds" in wish) return wish.qpu_seconds;
  return "bytes" in wish ? wish.bytes : undefined;
}
