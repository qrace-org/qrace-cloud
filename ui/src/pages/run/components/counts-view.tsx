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
import { useMemo, useState } from "react";
import { DataTable, SortHeader } from "@/components/ui/data-table";
import { Label } from "@/components/ui/label";
import { SelectInput } from "@/components/ui/select-input";
import type { JobResult } from "@/lib/api/jobs";
import { getCircuitCounts, type OutcomeCount } from "@/lib/qasm/counts";

const COLUMNS: ColumnDef<OutcomeCount>[] = [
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

/** Shows how often each outcome of a job came up, of one circuit at a time. */
export function CountsView({ result }: Props) {
  const circuits = useMemo(() => getCircuitCounts(result), [result]);
  const [index, setIndex] = useState(0);
  const circuit = circuits[index];
  if (!circuit) return <p className="text-muted-foreground">No counts</p>;

  return (
    <div className="grid grid-cols-1 gap-4">
      {circuits.length > 1 && (
        <div className="grid gap-2">
          <Label htmlFor="circuit">Circuit</Label>
          <SelectInput
            id="circuit"
            value={`${index}`}
            onChange={(index) => setIndex(Number(index))}
            options={circuits.map(({ name }, index) => ({
              value: `${index}`,
              text: name,
            }))}
          />
        </div>
      )}
      <DataTable
        key={index}
        columns={COLUMNS}
        data={circuit.counts}
        emptyText="No counts"
      />
    </div>
  );
}

interface Props {
  result: JobResult;
}

function ShareBar({ share }: { share: number }) {
  const percent = `${(share * 100).toFixed(1)}%`;
  return (
    <div className="flex items-center gap-3">
      <div className="h-3 flex-1 rounded-sm bg-muted">
        <div
          className="h-full rounded-sm bg-primary"
          style={{ width: percent }}
        />
      </div>
      <span className="w-12 text-right tabular-nums">{percent}</span>
    </div>
  );
}
