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


import type { Column } from "@tanstack/react-table";
import { ArrowDown, ArrowUp, ArrowUpDown } from "lucide-react";

const ICONS = { asc: ArrowUp, desc: ArrowDown, unsorted: ArrowUpDown };

/** The header of a column, which sorts by it. */
export function SortHeader<TData, TValue>({
  column,
  label,
}: Props<TData, TValue>) {
  const order = column.getIsSorted() || "unsorted";
  const Icon = ICONS[order];

  return (
    <button
      type="button"
      className="flex items-center gap-1"
      onClick={() => column.toggleSorting(order === "asc")}
    >
      {label}
      <Icon className="h-4 w-4" aria-hidden />
    </button>
  );
}

interface Props<TData, TValue> {
  column: Column<TData, TValue>;
  label: string;
}
