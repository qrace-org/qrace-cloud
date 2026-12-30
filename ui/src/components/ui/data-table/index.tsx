import {
  ColumnDef,
  ColumnFiltersState,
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
import {
  ChevronLeft,
  ChevronRight,
  Filter,
  RefreshCcw,
  Search,
} from "lucide-react";
import { Popover, PopoverContent, PopoverTrigger } from "../popover";
import { DataFilterForm, DataTableFormConfig } from "./filter-form";
import { DataTableRow } from "./table-row";
import { Input } from "../input";
import { Sheet, SheetContent } from "../sheet";
export type { DataTableFormConfig, DataTableFilterField } from "./filter-form";
export { SortHeader } from "./sort-header";

export function DataTable<TData, TValue>({
  columns,
  data,
  filterFormProps,
  onRefreshData,
  onRowClick,
  getDrawerContent,
  searchLabel,
  emptyText = "No results",
  options = {},
}: Props<TData, TValue>) {
  const [sorting, setSorting] = React.useState<SortingState>([]);
  const [columnFilters, setColumnFilters] = React.useState<ColumnFiltersState>(
    []
  );
  const [search, setSearch] = React.useState("");
  const [drawerRowId, setDrawerRowId] = React.useState("");
  const [isDrawerOpen, setIsDrawerOpen] = React.useState(false);
  const currentFiltersMap: {
    [k: string]: string | number | readonly string[] | undefined;
  } = React.useMemo(
    () =>
      columnFilters.reduce(
        (prev, curr) => ({ ...prev, [curr.id]: curr.value }),
        {}
      ),
    [columnFilters]
  );
  const isFiltered = columnFilters.length > 0;

  const table = useReactTable({
    data,
    columns,
    getCoreRowModel: getCoreRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
    onSortingChange: setSorting,
    getSortedRowModel: getSortedRowModel(),
    onColumnFiltersChange: setColumnFilters,
    getFilteredRowModel: getFilteredRowModel(),
    getRowId: getRowKey,
    ...options,
    state: {
      sorting,
      columnFilters,
      globalFilter: search,
      ...(options.state || {}),
    },
  });

  // a row that is gone closes its panel
  const drawerRow = table.getCoreRowModel().rowsById[drawerRowId];

  function openDrawer({ id }: Row<TData>) {
    setDrawerRowId(id);
    setIsDrawerOpen(true);
  }

  const isFilterFormAvailable = !!filterFormProps;

  const onFilterSubmit = (values: object) => {
    for (const [key, value] of Object.entries(values)) {
      table.getColumn(key)?.setFilterValue(value);
    }
  };

  return (
    <div>
      <div className="flex justify-end gap-2">
        {searchLabel && (
          <div className="relative mb-3 mr-auto w-full max-w-xs">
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
              onChange={(event) => setSearch(event.target.value)}
            />
          </div>
        )}
        {onRefreshData && (
          <IconButton
            variant="outline"
            className="mb-3 rounded-lg"
            Icon={RefreshCcw}
            aria-label="Refresh"
            onClick={onRefreshData}
          />
        )}
        {isFilterFormAvailable && (
          <Popover>
            <PopoverTrigger asChild>
              <IconButton
                variant="outline"
                className="mb-3 rounded-lg"
                Icon={Filter}
                aria-label="Filter"
                iconClassName={isFiltered ? "fill-secondary-foreground" : ""}
              />
            </PopoverTrigger>
            <PopoverContent>
              <DataFilterForm
                onSubmit={onFilterSubmit}
                onReset={() => setColumnFilters([])}
                fieldsConfig={filterFormProps}
                isFiltered={isFiltered}
                values={currentFiltersMap}
              />
            </PopoverContent>
          </Popover>
        )}
      </div>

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
                            header.getContext()
                          )}
                    </TableHead>
                  );
                })}
              </TableRow>
            ))}
          </TableHeader>
          <TableBody>
            {table.getRowModel().rows?.length ? (
              table.getRowModel().rows.map((row) => (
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
        <Sheet open={isDrawerOpen && !!drawerRow} onOpenChange={setIsDrawerOpen}>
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
  filterFormProps?: DataTableFormConfig;
  onRefreshData?: () => void;
  /** What a panel at the side shows of a row that is clicked, with a `SheetTitle`. */
  getDrawerContent?: (row: Row<TData>) => React.ReactElement;
  onRowClick?: (row: Row<TData>) => void;
  /** Names a field that finds rows by any of their texts. There is none without it. */
  searchLabel?: string;
  /** What to say if there is no data at all. */
  emptyText?: string;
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
