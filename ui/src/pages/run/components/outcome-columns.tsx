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
import type { OutcomeCount } from "@/lib/qasm/counts";
import { ShareBar } from "./share-bar";

export const OUTCOME_COLUMNS: ColumnDef<OutcomeCount>[] = [
  {
    accessorKey: "outcome",
    header: ({ column }) => <SortHeader label="Outcome" column={column} />,
    cell: ({ row }) => (
      <span className="break-all font-mono">{row.original.outcome}</span>
    ),
  },
  {
    accessorKey: "count",
    header: ({ column }) => <SortHeader label="Count" column={column} />,
  },
  {
    accessorKey: "share",
    header: ({ column }) => <SortHeader label="Share" column={column} />,
    cell: ({ row }) => <ShareBar share={row.original.share} />,
    meta: { headerClassName: "w-1/2" },
  },
];
