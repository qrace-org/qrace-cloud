import {
  ColumnDef,
  Row,
  SortDirection,
  SortingState,
  TableOptions,
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getPaginationRowModel,
  getSortedRowModel,
  useReactTable,
} from "@tanstack/react-table";

import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import React from "react";
import { IconButton } from "../button";
import { ChevronLeft, ChevronRight, Search } from "lucide-react";
import { DataTableRow } from "./table-row";
import { Input } from "../input";
import { Sheet, SheetContent } from "../sheet";
export { SortHeader } from "./sort-header";

export function DataTable<TData, TValue>({
  columns,
  data,
  onRowClick,
  getDrawerContent,
  searchLabel,
  emptyText = "No results",
  loadMore,
  options = {},
}: Props<TData, TValue>) {
  const [sorting, setSorting] = React.useState<SortingState>([]);
  const [search, setSearch] = React.useState("");
  const [drawerRowId, setDrawerRowId] = React.useState("");
  const [isDrawerOpen, setIsDrawerOpen] = React.useState(false);

  const table = useReactTable({
    data,
    columns,
    getCoreRowModel: getCoreRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
    onSortingChange: (sorting) => {
      setSorting(sorting);
      table.setPageIndex(0);
    },
    // it would render again for each new array of data, without end while something beside the table is loading
    autoResetPageIndex: false,
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getRowId: getRowKey,
    ...options,
    state: {
      sorting,
      globalFilter: search,
      ...(options.state || {}),
    },
  });

  // a row that is gone closes its panel
  const drawerRow = table.getCoreRowModel().rowsById[drawerRowId];

  const { pageIndex } = table.getState().pagination;
  const lastPage = Math.max(table.getPageCount() - 1, 0);
  React.useEffect(() => {
    if (pageIndex > lastPage) table.setPageIndex(lastPage);
  }, [table, pageIndex, lastPage]);

  const isAtEnd = pageIndex >= lastPage;
  const isOfWholeList = search !== "" || sorting.length > 0;
  React.useEffect(() => {
    if (isAtEnd || isOfWholeList) loadMore?.();
  }, [loadMore, isAtEnd, isOfWholeList]);

  function openDrawer({ id }: Row<TData>) {
    setDrawerRowId(id);
    setIsDrawerOpen(true);
  }

  return (
    <div>
      {searchLabel && (
        <div className="relative mb-3 w-full max-w-xs">
          <Search
            aria-hidden
            className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
          />
          <Input
            type="search"
            aria-label={searchLabel}
            placeholder="Search…"
            className="pl-9"
            value={search}
            onChange={(event) => {
              setSearch(event.target.value);
              table.setPageIndex(0);
            }}
          />
        </div>
      )}

      <div
        // a panel gives the focus to it if what opened the panel is gone
        data-list
        tabIndex={-1}
        className="overflow-hidden rounded-lg border border-border/80 bg-card focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <Table>
          <TableHeader>
            {table.getHeaderGroups().map((headerGroup) => (
              <TableRow key={headerGroup.id}>
                {headerGroup.headers.map((header) => {
                  return (
                    <TableHead
                      key={header.id}
                      aria-sort={getAriaSort(header.column.getIsSorted())}
                      className={
                        header.column.columnDef.meta?.headerClassName ?? ""
                      }
                    >
                      {header.isPlaceholder
                        ? null
                        : flexRender(
                            header.column.columnDef.header,
                            header.getContext(),
                          )}
                    </TableHead>
                  );
                })}
              </TableRow>
            ))}
          </TableHeader>
          <TableBody>
            {table.getRowModel().rows?.length ? (
              table
                .getRowModel()
                .rows.map((row) => (
                  <DataTableRow
                    key={row.id}
                    row={row}
                    onClick={getDrawerContent ? openDrawer : onRowClick}
                  />
                ))
            ) : (
              <TableRow>
                <TableCell
                  colSpan={columns.length}
                  className="h-24 text-center"
                >
                  {data.length === 0 ? emptyText : "No results"}
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>
      {table.getPageCount() > 1 && (
        <div className="mt-3 flex items-center justify-end gap-2">
          <IconButton
            Icon={ChevronLeft}
            aria-label="Previous page"
            className="h-8 w-8 rounded-lg"
            variant="outline"
            onClick={() => table.previousPage()}
            disabled={!table.getCanPreviousPage()}
          />
          <IconButton
            Icon={ChevronRight}
            aria-label="Next page"
            variant="outline"
            className="h-8 w-8 rounded-lg"
            onClick={() => table.nextPage()}
            disabled={!table.getCanNextPage()}
          />
        </div>
      )}
      {getDrawerContent && (
        <Sheet
          open={isDrawerOpen && !!drawerRow}
          onOpenChange={setIsDrawerOpen}
        >
          <SheetContent
            aria-describedby={undefined}
            className="overflow-y-auto sm:max-w-md"
          >
            {drawerRow && getDrawerContent(drawerRow)}
          </SheetContent>
        </Sheet>
      )}
    </div>
  );
}

interface Props<TData, TValue> {
  columns: ColumnDef<TData, TValue>[];
  data: TData[];
  /** What a panel at the side shows of a row that is clicked, with a `SheetTitle`. */
  getDrawerContent?: (row: Row<TData>) => React.ReactElement;
  onRowClick?: (row: Row<TData>) => void;
  /** Names a field that finds rows by any of their texts. There is none without it. */
  searchLabel?: string;
  /** What to say if there is no data at all. */
  emptyText?: string;
  /**
   * Loads more rows. There is none if all are there, or while some are loading. It is called on the last page, and for
   * as long as one searches or sorts, which is of the whole list.
   */
  loadMore?: () => void;
  options?: Partial<TableOptions<TData>>;
}

function getAriaSort(order: SortDirection | false) {
  if (!order) return undefined;
  return order === "asc" ? "ascending" : "descending";
}

function getRowKey<TData>(row: TData, index: number): string {
  const id = (row as { id?: unknown }).id;
  return typeof id === "string" ? id : String(index);
}
