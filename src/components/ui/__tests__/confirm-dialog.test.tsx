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


import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { ConfirmDialog } from "../confirm-dialog";

it("does nothing until one confirms", async () => {
  const onConfirm = vi.fn(async () => {});
  await openDialog(onConfirm);

  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(onConfirm).not.toHaveBeenCalled();
});

it("has a red button for what destroys", async () => {
  await openDialog(async () => {});

  expect(screen.getByRole("button", { name: "Delete" })).toHaveClass("bg-destructive");
});

it("closes once it is done", async () => {
  const onConfirm = vi.fn(async () => {});
  const dialog = await openDialog(onConfirm);

  await userEvent.click(screen.getByRole("button", { name: "Delete" }));

  expect(onConfirm).toHaveBeenCalledOnce();
  expect(dialog).not.toBeInTheDocument();
});

it("stays, and says why, if it fails", async () => {
  await openDialog(async () => {
    throw new Error("the cloud does not answer");
  });

  await userEvent.click(screen.getByRole("button", { name: "Delete" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("the cloud does not answer");
  expect(screen.getByRole("dialog", { name: "Delete this token?" })).toBeVisible();
});

async function openDialog(onConfirm: () => Promise<unknown>) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <ConfirmDialog
        trigger={<button>Ask</button>}
        title="Delete this token?"
        description="Programs that use it are refused at once."
        confirmText="Delete"
        isDestructive
        onConfirm={onConfirm}
      />
    </QueryClientProvider>,
  );
  await userEvent.click(screen.getByRole("button", { name: "Ask" }));
  return screen.getByRole("dialog");
}
