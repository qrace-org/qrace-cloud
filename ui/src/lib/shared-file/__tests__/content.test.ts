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

import { ChangeSet, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { CloudError } from "@/lib/api/client";
import type { FileEvent } from "@/lib/api/events";
import type { FileChange, OpenFile } from "@/lib/api/files";
import {
  connectContent,
  dismissUnsaved,
  saveContent,
  waitForContent,
} from "../content";

const ADDRESS = { projectId: "1", fileId: "7" };
const api = vi.hoisted(() => ({
  getFile: vi.fn(),
  getChanges: vi.fn(),
  sendChanges: vi.fn(),
}));
const listeners = vi.hoisted(() => new Set<(event: FileEvent) => void>());
vi.mock("@/lib/api/files", () => api);
vi.mock("@/lib/api/events", () => ({
  watchFiles: (listener: (event: FileEvent) => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
}));

let file: FakeFile;
let views: EditorView[] = [];

beforeEach(() => {
  file = new FakeFile("h q;");
  api.getFile.mockImplementation(file.getFile);
  api.getChanges.mockImplementation(file.getChanges);
  api.sendChanges.mockImplementation(file.sendChanges);
  listeners.clear();
  api.sendChanges.mockClear();
  api.getChanges.mockClear();
});

afterEach(async () => {
  api.sendChanges.mockImplementation(file.sendChanges);
  for (const view of views) await saveContent(view);
  views = [];
});

it("saves what is typed", async () => {
  const onState = vi.fn();
  const view = openFile(onState);

  type(view, 0, "x q;\n");
  expect(onState).toHaveBeenLastCalledWith({ isSaved: false });
  await saveContent(view);

  expect(file.content.toString()).toBe("x q;\nh q;");
  expect(onState).toHaveBeenLastCalledWith({ isSaved: true });
});

it("makes the same text of what two type at once", async () => {
  const [ada, eve] = [openFile(), openFile()];

  type(ada, 0, "x q;\n");
  type(eve, 4, "\nz q;");
  await Promise.all([saveContent(ada), saveContent(eve)]);
  tell({ kind: "file", project_id: "1", id: "7", revision: file.revision });
  await Promise.all([waitForContent(ada), waitForContent(eve)]);

  expect(file.content.toString()).toBe("x q;\nh q;\nz q;");
  expect(ada.state.doc.toString()).toBe(file.content.toString());
  expect(eve.state.doc.toString()).toBe(file.content.toString());
});

it("takes what was written after the file was read", async () => {
  const read = { content: "h q;", revision: 0 } as OpenFile;
  const ada = openFile();
  type(ada, 0, "x q;\n");
  await saveContent(ada);

  const late = openEditor(read);
  await waitForContent(late);

  expect(late.state.doc.toString()).toBe("x q;\nh q;");
});

it("does not write twice what the cloud took without an answer", async () => {
  const view = openFile();
  loseNextAnswer();

  type(view, 0, "x q;\n");
  await expect(saveContent(view)).rejects.toThrow();
  await saveContent(view);

  expect(file.content.toString()).toBe("x q;\nh q;");
  expect(view.state.doc.toString()).toBe("x q;\nh q;");
});

it("says that there is no room, which is a conflict that nobody else made", async () => {
  const view = openFile();
  api.sendChanges.mockRejectedValue(new CloudError(409, "no room is left"));

  type(view, 0, "x");

  await expect(saveContent(view)).rejects.toThrow("no room is left");
});

it("keeps what was typed while the cloud forgot what others changed", async () => {
  const [ada, eve] = [openFile(), openFile()];
  type(ada, 0, "x q;\n");
  type(eve, 4, "\nz q;");
  type(eve, 9, "\ny q;");
  await saveContent(eve);
  file.forgetChanges();

  await saveContent(ada);
  type(ada, 0, "// ");
  await saveContent(ada);

  expect(file.content.toString()).toBe("// x q;\nh q;\nz q;\ny q;");
  expect(ada.state.doc.toString()).toBe(file.content.toString());
});

it("keeps each change in its place when others changed the file around it meanwhile", async () => {
  file.content = Text.of(["a;", "b;", "c;", "d;"]);
  const [ada, eve] = [openFile(), openFile()];
  ada.dispatch({ changes: { from: 3, to: 6 } });
  type(ada, 3, "ada;\n");
  type(eve, 0, "first;\n");
  type(eve, eve.state.doc.length, "\nlast;");
  await saveContent(eve);
  file.forgetChanges();

  await saveContent(ada);

  expect(file.content.toString()).toBe("first;\na;\nada;\nc;\nd;\nlast;");
  expect(ada.state.doc.toString()).toBe(file.content.toString());
});

it("puts nothing between the letters of a line that others changed meanwhile", async () => {
  file.content = Text.of(["h q[0];", "x q[1];", "cz q[0], q[1];"]);
  const [ada, eve] = [openFile(), openFile()];
  ada.dispatch({ changes: { from: 8, to: 16 } });
  eve.dispatch({ changes: { from: 8, to: 15, insert: "y q[1];" } });
  await saveContent(eve);
  file.forgetChanges();

  await saveContent(ada);

  const lines = ["h q[0];", "y q[1];", "cz q[0], q[1];"];
  expect(file.content.toString()).toBe(lines.join("\n"));
});

it("says why it is not saved until it is", async () => {
  const onState = vi.fn();
  const view = openFile(onState);
  const error = new CloudError(409, "no room is left");
  api.sendChanges.mockRejectedValueOnce(error);
  type(view, 0, "x");
  await vi.waitFor(
    () => expect(onState).toHaveBeenLastCalledWith({ isSaved: false, error }),
    { timeout: 2000 },
  );

  type(view, 0, "y");
  expect(onState).toHaveBeenLastCalledWith({ isSaved: false, error });
  await saveContent(view);

  expect(onState).toHaveBeenLastCalledWith({ isSaved: true });
});

it("does not write twice what the cloud took without an answer, and then forgot", async () => {
  const [ada, eve] = [openFile(), openFile()];
  loseNextAnswer();
  type(ada, 0, "x q;\n");
  await expect(saveContent(ada)).rejects.toThrow();
  type(ada, 0, "// ");
  type(eve, 4, "\ny q;");
  await saveContent(eve);
  file.forgetChanges();

  await saveContent(ada);

  expect(file.content.toString()).toBe("// x q;\nh q;\ny q;");
  expect(ada.state.doc.toString()).toBe(file.content.toString());
});

it("takes no text that is longer than a file may be", () => {
  const onState = vi.fn();
  const view = openFile(onState);

  type(view, 0, "x".repeat(1024 * 1024));

  expect(view.state.doc.toString()).toBe("h q;");
  expect(onState).toHaveBeenLastCalledWith({
    isSaved: true,
    error: new Error("A file has at most 1 MiB"),
  });
});

it("sends what was typed last when it is closed", async () => {
  const view = openFile();
  type(view, 0, "x q;\n");

  view.destroy();

  await vi.waitFor(() => expect(file.content.toString()).toBe("x q;\nh q;"));
  expect(listeners.size).toBe(0);
});

it("tries until the cloud answers after it is closed, and has the browser ask until then", async () => {
  vi.useFakeTimers();
  const view = openFile();
  api.sendChanges.mockRejectedValueOnce(new Error("offline"));
  type(view, 0, "x q;\n");

  view.destroy();
  await vi.advanceTimersByTimeAsync(0);
  expect(isAsked()).toBe(true);
  await vi.advanceTimersByTimeAsync(10_000);
  vi.useRealTimers();

  expect(file.content.toString()).toBe("x q;\nh q;");
  expect(isAsked()).toBe(false);
});

it("keeps what was typed until the project is unlocked again, also once it is closed", async () => {
  vi.useFakeTimers();
  const view = openFile();
  api.sendChanges.mockRejectedValueOnce(new CloudError(423, "locked"));
  type(view, 0, "x q;\n");

  view.destroy();
  await vi.advanceTimersByTimeAsync(0);
  expect(isAsked()).toBe(true);
  await vi.advanceTimersByTimeAsync(10_000);
  vi.useRealTimers();

  expect(file.content.toString()).toBe("x q;\nh q;");
});

it("gives up on a file that is deleted once it is closed", async () => {
  const view = openFile();
  api.sendChanges.mockRejectedValue(new CloudError(404, "no such file"));
  type(view, 0, "x");

  view.destroy();

  await vi.waitFor(() => expect(isAsked()).toBe(false));
});

it("sends nothing that was given up", async () => {
  const view = openFile();
  type(view, 0, "x");

  dismissUnsaved(view);
  view.destroy();

  expect(isAsked()).toBe(false);
  expect(api.sendChanges).not.toHaveBeenCalled();
});

it("does not ask for what was given up while the cloud was looked at", async () => {
  const view = openFile();
  type(view, 0, "x");
  tell({ kind: "file", project_id: "1", id: "7", revision: 1 });

  dismissUnsaved(view);
  view.destroy();
  await vi.waitFor(() => expect(api.getChanges).toHaveBeenCalled());
  await new Promise((resolve) => setTimeout(resolve));

  expect(isAsked()).toBe(false);
});

/** Whether the browser asks before the page is closed. */
function isAsked(): boolean {
  const leave = new Event("beforeunload", { cancelable: true });
  return !window.dispatchEvent(leave);
}

/** Has the cloud take what is sent next without an answer. */
function loseNextAnswer() {
  api.sendChanges.mockImplementationOnce(
    async (...call: Parameters<FakeFile["sendChanges"]>) => {
      await file.sendChanges(...call);
      throw new Error("the cloud does not answer");
    },
  );
}

function openFile(onState = vi.fn()): EditorView {
  const content = file.content.toString();
  return openEditor({ content, revision: file.revision } as OpenFile, onState);
}

function openEditor(opened: OpenFile, onState = vi.fn()): EditorView {
  const view = new EditorView({
    doc: opened.content,
    extensions: connectContent(ADDRESS, opened, onState),
  });
  views.push(view);
  return view;
}

function type(view: EditorView, from: number, insert: string) {
  view.dispatch({ changes: { from, insert } });
}

function tell(event: FileEvent) {
  listeners.forEach((listener) => listener(event));
}

/** A file at the cloud, which takes changes as the real one does: only those to its last revision. */
class FakeFile {
  readonly changes: FileChange[] = [];
  content: Text;
  /** The first revision since which the changes are known. */
  private kept = 0;

  constructor(content: string) {
    this.content = Text.of(content.split("\n"));
  }

  get revision(): number {
    return this.changes.length;
  }

  forgetChanges() {
    this.kept = this.revision;
  }

  getFile = async (_address: unknown, clientId: string) => {
    const ids = this.changes.map(({ client_id }) => client_id);
    return {
      content: this.content.toString(),
      revision: this.revision,
      client_revision: ids.lastIndexOf(clientId) + 1 || undefined,
    };
  };

  getChanges = async (_address: unknown, since: number) => {
    if (since < this.kept) throw new CloudError(410, "too old");
    return this.changes.slice(since);
  };

  sendChanges = async (
    _address: unknown,
    client_id: string,
    revision: number,
    changes: unknown[],
  ) => {
    if (revision !== this.revision)
      throw new CloudError(409, "others were first");
    for (const change of changes) {
      this.content = ChangeSet.fromJSON(change).apply(this.content);
      this.changes.push({ client_id, change: change as FileChange["change"] });
    }
  };
}
