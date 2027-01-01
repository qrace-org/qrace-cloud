import { render, screen } from "@testing-library/react";
import "@testing-library/jest-dom";
import userEvent from "@testing-library/user-event";
import { ColumnDef } from "@tanstack/react-table";
import { describe, expect, it, vi } from "vitest";
import { DataTable } from "../data-table";
import { SheetTitle } from "../sheet";

type Item = { id: string; name: string };

const columns: ColumnDef<Item>[] = [{ accessorKey: "name", header: "Name" }];

describe("DataTable", () => {
  it("keeps a selected row selected when the data is reordered", () => {
    const rowSelection = { b: true };

    render(
      <DataTable
        columns={columns}
        data={[
          { id: "b", name: "Bravo" },
          { id: "a", name: "Alpha" },
        ]}
        options={{ state: { rowSelection } }}
      />,
    );

    expect(screen.getByText("Bravo").closest("tr")).toHaveAttribute(
      "data-state",
      "selected",
    );
    expect(screen.getByText("Alpha").closest("tr")).not.toHaveAttribute(
      "data-state",
      "selected",
    );
  });
});

describe("the panel", () => {
  const table = (data: Item[]) => (
    <DataTable
      columns={columns}
      data={data}
      getDrawerContent={({ original }) => (
        <SheetTitle>More of {original.name}</SheetTitle>
      )}
    />
  );

  it("shows more of the row that is clicked, for as long as it is there", async () => {
    const { rerender } = render(table([{ id: "a", name: "Alpha" }]));

    await userEvent.click(screen.getByText("Alpha"));
    expect(screen.getByRole("dialog", { name: "More of Alpha" })).toBeVisible();

    rerender(table([{ id: "b", name: "Bravo" }]));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await vi.waitFor(() =>
      expect(screen.getByRole("table").closest("[data-list]")).toHaveFocus(),
    );
  });

  it("stays closed when another button of the row is clicked", async () => {
    const remove = { id: "remove", cell: () => <button type="button">Remove</button> };
    render(
      <DataTable
        columns={[...columns, remove]}
        data={[{ id: "a", name: "Alpha" }]}
        getDrawerContent={() => <SheetTitle>More</SheetTitle>}
      />,
    );

    await userEvent.click(screen.getByRole("button", { name: "Remove" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it.each(["{Enter}", "[Space]"])("opens and closes with %s", async (key) => {
    render(table([{ id: "a", name: "Alpha" }]));

    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Alpha" })).toHaveFocus();
    await userEvent.keyboard(key);
    expect(screen.getByRole("dialog", { name: "More of Alpha" })).toBeVisible();

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await vi.waitFor(() =>
      expect(screen.getByRole("button", { name: "Alpha" })).toHaveFocus(),
    );
  });
});

it("finds rows by what one types", async () => {
  const data = [
    { id: "a", name: "Alpha" },
    { id: "b", name: "Bravo" },
  ];
  render(<DataTable columns={columns} data={data} searchLabel="Search names" />);

  await userEvent.type(screen.getByRole("searchbox", { name: "Search names" }), "bra");

  expect(screen.getByText("Bravo")).toBeVisible();
  expect(screen.queryByText("Alpha")).not.toBeInTheDocument();
});

it("says that there is nothing yet", () => {
  render(<DataTable columns={columns} data={[]} emptyText="You have no names yet." />);

  expect(screen.getByText("You have no names yet.")).toBeVisible();
});

it("stays on its page when the data changes, for as long as there is one", async () => {
  const makeRows = (count: number) =>
    Array.from({ length: count }, (_, index) => ({ id: `row ${index + 1}` }));
  const columns = [{ accessorKey: "id", header: "Id" }];
  const { rerender } = render(<DataTable columns={columns} data={makeRows(25)} />);
  await userEvent.click(screen.getByRole("button", { name: "Next page" }));
  await userEvent.click(screen.getByRole("button", { name: "Next page" }));
  expect(screen.getByText("row 21")).toBeVisible();

  rerender(<DataTable columns={columns} data={makeRows(26)} />);
  expect(screen.getByText("row 26")).toBeVisible();

  rerender(<DataTable columns={columns} data={makeRows(12)} />);
  expect(screen.getByText("row 12")).toBeVisible();
});

describe("a list that is longer than what is loaded", () => {
  const data = Array.from({ length: 25 }, (_, index) => ({
    id: String(index),
    name: `Row ${index}`,
  }));

  it("loads more once one comes to the last page", async () => {
    const loadMore = vi.fn();
    render(<DataTable columns={columns} data={data} loadMore={loadMore} />);
    await userEvent.click(screen.getByRole("button", { name: "Next page" }));
    expect(loadMore).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole("button", { name: "Next page" }));

    expect(loadMore).toHaveBeenCalled();
  });

  it("loads more to search the whole list", async () => {
    const loadMore = vi.fn();
    render(
      <DataTable
        columns={columns}
        data={data}
        loadMore={loadMore}
        searchLabel="Search names"
      />,
    );
    expect(loadMore).not.toHaveBeenCalled();

    await userEvent.type(screen.getByRole("searchbox"), "Row");

    expect(loadMore).toHaveBeenCalled();
  });
});
