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
  type Point,
  PROPERTIES,
  type Property,
} from "./calibration-values";

/** Lists what was measured of each qubit. */
export function CalibrationDataTable({ qubits, properties }: Props) {
  const rows = useMemo(() => makeRows(qubits, properties), [qubits, properties]);
  const columns = useMemo(() => makeColumns(rows, properties), [rows, properties]);
  return <DataTable columns={columns} data={rows} />;
}

interface Props {
  qubits: Qubit[];
  properties: Property[];
}

/** What was measured of a qubit, by property. */
type Row = { index: number; name: string } & Partial<Record<Property, Point>>;

function makeRows(qubits: Qubit[], properties: Property[]): Row[] {
  const points = properties.map((property) => getPoints(qubits, property));
  return qubits.map((qubit, index) => ({
    index,
    name: String(qubit.name ?? ""),
    ...Object.fromEntries(
      properties.map((property, column) => [property, points[column][index]]),
    ),
  }));
}

function makeColumns(rows: Row[], properties: Property[]): ColumnDef<Row>[] {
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
    ...properties.map((property) => makeColumn(rows, property)),
  ];
}

function makeColumn(rows: Row[], property: Property): ColumnDef<Row> {
  const unit = rows.find((row) => row[property]?.unit)?.[property]?.unit;
  const label = PROPERTIES[property];
  return {
    id: property,
    accessorFn: (row) => row[property]?.value,
    sortUndefined: "last",
    header: ({ column }) => (
      <SortHeader label={unit ? `${label} (${unit})` : label} column={column} />
    ),
    cell: ({ row }) => {
      const { value, date } = row.original[property]!;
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
