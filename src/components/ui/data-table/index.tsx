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
import React, { Fragment } from "react";
import { IconButton } from "../button";
import { ChevronLeft, ChevronRight, Filter, RefreshCcw } from "lucide-react";
import { Popover, PopoverContent, PopoverTrigger } from "../popover";
import { DataFilterForm, DataTableFormConfig } from "./filter-form";
import { DataTableRow } from "./table-row";
import { Sheet, SheetContent, SheetTrigger } from "../sheet";
import { cn } from "@/lib/utils";
export type { DataTableFormConfig, DataTableFilterField } from "./filter-form";
export { SortHeader } from "./sort-header";

export function DataTable<TData, TValue>({
  columns,
  data,
  filterFormProps,
  onRefreshData,
  onRowClick,
  getDrawerContent,
  options = {},
}: Props<TData, TValue>) {
  const [sorting, setSorting] = React.useState<SortingState>([]);
  const [columnFilters, setColumnFilters] = React.useState<ColumnFiltersState>(
    []
  );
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
      ...(options.state || {}),
    },
  });

  const isFilterFormAvailable = !!filterFormProps;

  const onFilterSubmit = (values: object) => {
    for (const [key, value] of Object.entries(values)) {
      table.getColumn(key)?.setFilterValue(value);
    }
  };

  return (
    <div>
      <div className="flex justify-end gap-2">
        {onRefreshData && (
          <IconButton
            variant="outline"
            className="mb-3 rounded-lg"
            Icon={RefreshCcw}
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

      <div className="overflow-hidden rounded-lg border border-border/80">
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
                <Fragment key={row.id}>
                  {getDrawerContent !== undefined ? (
                    <DetailDrawer row={row} getDrawerContent={getDrawerContent}>
                      <DataTableRow row={row} onClick={onRowClick} />
                    </DetailDrawer>
                  ) : (
                    <DataTableRow row={row} onClick={onRowClick} />
                  )}
                </Fragment>
              ))
            ) : (
              <TableRow>
                <TableCell
                  colSpan={columns.length}
                  className="h-24 text-center"
                >
                  No results.
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>
      <div className="mt-3 flex items-center justify-end gap-2">
        <IconButton
          Icon={ChevronLeft}
          className="h-8 w-8 rounded-lg"
          variant="outline"
          onClick={() => table.previousPage()}
          disabled={!table.getCanPreviousPage()}
        />
        <IconButton
          Icon={ChevronRight}
          variant="outline"
          className="h-8 w-8 rounded-lg"
          onClick={() => table.nextPage()}
          disabled={!table.getCanNextPage()}
        />
      </div>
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
  options?: Partial<TableOptions<TData>>;
}

function DetailDrawer<TData>({
  row,
  drawerClassName,
  getDrawerContent,
  children,
}: React.PropsWithChildren<DetailDrawerProps<TData>>) {
  return (
    <Sheet>
      <SheetTrigger asChild>{children}</SheetTrigger>
      <SheetContent className={cn("overflow-y-auto", drawerClassName)}>
        {getDrawerContent(row)}
      </SheetContent>
    </Sheet>
  );
}

interface DetailDrawerProps<TData> {
  row: Row<TData>;
  drawerClassName?: string;
  getDrawerContent: (row: Row<TData>) => React.ReactElement;
}

function getAriaSort(order: SortDirection | false) {
  if (!order) return undefined;
  return order === "asc" ? "ascending" : "descending";
}

function getRowKey<TData>(row: TData, index: number): string {
  const id = (row as { id?: unknown }).id;
  return typeof id === "string" ? id : String(index);
}
