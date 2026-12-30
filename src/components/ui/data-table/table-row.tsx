import { Row, flexRender } from "@tanstack/react-table";
import { TableCell, TableRow } from "@/components/ui/table";
import { cn } from "@/lib/utils";
import React from "react";

export const DataTableRow = React.forwardRef(function <TData>(
  { row, onClick }: Props<TData>,
  ref: React.ForwardedRef<HTMLTableRowElement>
) {
  return (
    <TableRow
      ref={ref}
      className={cn(
        onClick &&
          "cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring",
      )}
      data-state={row.getIsSelected() && "selected"}
      tabIndex={onClick && 0}
      onClick={() => onClick?.(row)}
      onKeyDown={(event) => {
        // a button in the row has its own answer to Enter
        if (event.key !== "Enter" || event.target !== event.currentTarget) return;
        // or else the same press reaches what opens
        event.preventDefault();
        onClick?.(row);
      }}
      data-id={row.index}
    >
      {row.getVisibleCells().map((cell) => (
        <TableCell
          key={cell.id}
          width={cell.column.columnDef.size}
          className={cell.column.columnDef.meta?.rowClassName ?? ""}
          data-header={cell.column.id}
        >
          {flexRender(cell.column.columnDef.cell, cell.getContext())}
        </TableCell>
      ))}
    </TableRow>
  );
}) as <T>(
  props: Props<T> & { ref?: React.ForwardedRef<HTMLTableRowElement> }
) => React.ReactNode;

interface Props<TData> {
  row: Row<TData>;
  onClick?: (row: Row<TData>) => void;
}
