import { Row, flexRender } from "@tanstack/react-table";
import { TableCell, TableRow } from "@/components/ui/table";
import { cn } from "@/lib/utils";
import React from "react";

export const DataTableRow = React.forwardRef(function <TData>(
  { row, onClick }: Props<TData>,
  ref: React.ForwardedRef<HTMLTableRowElement>
) {
  function handleClick(event: React.MouseEvent<HTMLTableRowElement>) {
    const opener = event.currentTarget.querySelector("button");
    const target = event.target as Element;
    const control = target.closest("a, button");
    // a click on another button of the row, or in the dialog that it opens, is not for the row
    if (!event.currentTarget.contains(target)) return;
    if (control && control !== opener) return;
    // the panel that opens gives the focus back to what had it
    opener?.focus();
    onClick?.(row);
  }

  return (
    <TableRow
      ref={ref}
      className={cn(onClick && "cursor-pointer")}
      data-state={row.getIsSelected() && "selected"}
      onClick={onClick && handleClick}
      data-id={row.index}
    >
      {row.getVisibleCells().map((cell, index) => {
        const content = flexRender(
          cell.column.columnDef.cell,
          cell.getContext()
        );
        return (
          <TableCell
            key={cell.id}
            width={cell.column.columnDef.size}
            className={cell.column.columnDef.meta?.rowClassName ?? ""}
            data-header={cell.column.id}
          >
            {onClick && index === 0 ? (
              <button
                type="button"
                aria-haspopup="dialog"
                className="rounded-sm text-left underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-card"
              >
                {content}
              </button>
            ) : (
              content
            )}
          </TableCell>
        );
      })}
    </TableRow>
  );
}) as <T>(
  props: Props<T> & { ref?: React.ForwardedRef<HTMLTableRowElement> }
) => React.ReactNode;

interface Props<TData> {
  row: Row<TData>;
  /** What a click on the row does, or on the button that its first cell then is. */
  onClick?: (row: Row<TData>) => void;
}
