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
import { useMemo } from "react";
import { DataTable, SortHeader } from "@/components/ui/data-table";
import { RelativeTime } from "@/components/ui/relative-time";
import type { Qubit } from "@/lib/api/devices";
import {
  formatNumber,
  getPoints,
  PARAMETERS,
  type Point,
  type Parameter,
} from "./parameter-values";

/** Lists what was measured of each qubit. */
export function ParametersTable({ qubits, parameters }: Props) {
  const rows = useMemo(() => makeRows(qubits, parameters), [qubits, parameters]);
  const columns = useMemo(() => makeColumns(rows, parameters), [rows, parameters]);
  return <DataTable columns={columns} data={rows} />;
}

interface Props {
  qubits: Qubit[];
  parameters: Parameter[];
}

/** What was measured of a qubit, by parameter. */
type Row = { index: number; name: string } & Partial<Record<Parameter, Point>>;

function makeRows(qubits: Qubit[], parameters: Parameter[]): Row[] {
  const points = parameters.map((parameter) => getPoints(qubits, parameter));
  return qubits.map((qubit, index) => ({
    index,
    name: String(qubit.name ?? ""),
    ...Object.fromEntries(
      parameters.map((parameter, column) => [parameter, points[column][index]]),
    ),
  }));
}

function makeColumns(rows: Row[], parameters: Parameter[]): ColumnDef<Row>[] {
  return [
    {
      accessorKey: "index",
      header: ({ column }) => <SortHeader label="Qubit" column={column} />,
      cell: ({ row: { original } }) => (
        <>
          <span className="font-medium">{original.index}</span>{" "}
          <span className="text-muted-foreground">{original.name}</span>
        </>
      ),
    },
    ...parameters.map((parameter) => makeColumn(rows, parameter)),
  ];
}

function makeColumn(rows: Row[], parameter: Parameter): ColumnDef<Row> {
  const unit = rows.find((row) => row[parameter]?.unit)?.[parameter]?.unit;
  const label = PARAMETERS[parameter];
  return {
    id: parameter,
    accessorFn: (row) => row[parameter]?.value,
    sortUndefined: "last",
    header: ({ column }) => (
      <SortHeader label={unit ? `${label} (${unit})` : label} column={column} />
    ),
    cell: ({ row }) => {
      const { value, date } = row.original[parameter]!;
      if (value === undefined) return "–";
      return (
        <>
          <span className="tabular-nums">{formatNumber(value)}</span>
          {date && (
            <span className="block text-xs text-muted-foreground">
              <RelativeTime time={date} />
            </span>
          )}
        </>
      );
    },
  };
}
