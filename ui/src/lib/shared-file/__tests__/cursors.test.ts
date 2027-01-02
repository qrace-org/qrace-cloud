// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { EditorView } from "@codemirror/view";
import { beforeEach, expect, it, vi } from "vitest";
import type { FileEvent } from "@/lib/api/events";
import type { OpenFile } from "@/lib/api/files";
import { connectContent } from "../content";
import { connectCursors } from "../cursors";

const ADDRESS = { projectId: "1", fileId: "7" };
const OF_EVE: FileEvent = {
  kind: "cursor",
  project_id: "1",
  file_id: "7",
  client_id: "eve-1",
  email: "eve@example.com",
  selection: { anchor: 2, head: 4 },
};
const sendCursor = vi.hoisted(() => vi.fn(async () => undefined));
const listeners = vi.hoisted(() => new Set<(event: FileEvent) => void>());
vi.mock("@/lib/api/files", () => ({
  sendCursor,
  getChanges: async () => [],
}));
vi.mock("@/lib/api/events", () => ({
  watchFiles: (listener: (event: FileEvent) => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
}));

beforeEach(() => {
  sendCursor.mockClear();
  listeners.clear();
});

it("shows where another writes, tells them of this cursor, and takes theirs away", async () => {
  const view = openEditor();
  expect(sendCursor).toHaveBeenCalledOnce();

  tell(OF_EVE);

  await vi.waitFor(() => expect(findNames(view)).toEqual(["eve"]));
  await vi.waitFor(() => expect(sendCursor).toHaveBeenCalledTimes(2));
  tell({ ...OF_EVE, selection: undefined });
  expect(findNames(view)).toEqual([]);
});

it("shows nothing of other files", async () => {
  const view = openEditor();

  tell({ ...OF_EVE, file_id: "8" });
  await Promise.resolve();

  expect(findNames(view)).toEqual([]);
});

it("says when it is closed", () => {
  const view = openEditor();

  view.destroy();

  expect(sendCursor).toHaveBeenLastCalledWith(
    ADDRESS,
    expect.any(String),
    undefined,
  );
});

function openEditor(): EditorView {
  const file = { content: "h q;", revision: 0 } as OpenFile;
  return new EditorView({
    doc: file.content,
    extensions: [
      connectContent(ADDRESS, file, () => undefined),
      connectCursors(ADDRESS),
    ],
  });
}

function findNames(view: EditorView): (string | null)[] {
  const names = view.dom.querySelectorAll(".cm-other-name");
  return [...names].map(({ textContent }) => textContent);
}

function tell(event: FileEvent) {
  listeners.forEach((listener) => listener(event));
}
