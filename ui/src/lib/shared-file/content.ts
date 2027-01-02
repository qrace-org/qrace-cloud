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

import {
  collab,
  getClientID,
  getSyncedVersion,
  receiveUpdates,
  sendableUpdates,
  type Update,
} from "@codemirror/collab";
import {
  ChangeSet,
  EditorState,
  type Extension,
  Text,
} from "@codemirror/state";
import {
  type EditorView,
  type PluginValue,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { CloudError } from "@/lib/api/client";
import { type FileEvent, watchFiles } from "@/lib/api/events";
import {
  type FileAddress,
  getChanges,
  getFile,
  type OpenFile,
  sendChanges,
} from "@/lib/api/files";
import { setUnsaved } from "./leave-warning";

const SAVE_MILLISECONDS = 1000;
const RETRY_MILLISECONDS = 10_000;
// the most that the cloud takes at once
const MAX_CHANGES = 200;
const MAX_LENGTH = 1024 * 1024;
// of an answer after which the same may be taken later
const PASSING_STATUSES = [408, 409, 429];

/** How far the cloud has what is in an editor. */
export interface SaveState {
  isSaved: boolean;
  /** Why it could not be saved. It is tried again. */
  error?: Error;
}

interface Settings {
  address: FileAddress;
  onState: (state: SaveState) => void;
}

/**
 * Keeps an editor and its file in the cloud the same, while several people write in it.
 *
 * The cloud puts everyone's changes in one order. Those that are typed here meanwhile are made to fit by CodeMirror.
 */
class SharedContent implements PluginValue {
  private timer?: ReturnType<typeof setTimeout>;
  /** What is under way: one thing after the other, so that the revision stands still meanwhile. */
  private work = Promise.resolve();
  /** What the cloud had at the revision that the editor has come to. */
  private synced: Text;
  private isClosed = false;
  private readonly stopWatching: () => void;

  constructor(
    private readonly view: EditorView,
    private readonly settings: Settings,
  ) {
    this.synced = view.state.doc;
    this.stopWatching = watchFiles((event) => this.handleEvent(event));
    // what was written after the file was read and before this listened
    this.fetchSince(Infinity);
  }

  update({ docChanged }: ViewUpdate) {
    if (!docChanged || this.isSaved()) return;
    this.notify({ isSaved: false });
    this.timer ??= setTimeout(() => this.tryToSave(), SAVE_MILLISECONDS);
  }

  /** Sends what was typed last, and tries so until the cloud has it. A view that is closed still takes the answers. */
  destroy() {
    this.isClosed = true;
    this.stopWatching();
    this.tryToSave();
  }

  /** Sends what was typed, after what is under way. */
  save(): Promise<void> {
    clearTimeout(this.timer);
    this.timer = undefined;
    return this.runNext(() => this.sendAll());
  }

  /** Waits until what the cloud has told of is in the editor. */
  waitForOthers(): Promise<void> {
    return this.runNext(async () => undefined);
  }

  private runNext(act: () => Promise<void>): Promise<void> {
    const result = this.work.then(act);
    this.work = result.catch(() => undefined);
    return result;
  }

  private handleEvent(event: FileEvent) {
    const isOfFile =
      event.kind === "file" && event.id === this.settings.address.fileId;
    if (!isOfFile && event.kind !== "everything") return;
    this.fetchSince(event.kind === "file" ? (event.revision ?? 0) : Infinity);
  }

  /** Takes what others wrote up to a revision, unless the editor has it. */
  private fetchSince(revision: number) {
    this.runNext(async () => {
      if (revision > getSyncedVersion(this.view.state)) await this.fetchAll();
    }).catch((error) => this.handleFailure(error));
  }

  private tryToSave() {
    this.save().catch((error) => {
      this.handleFailure(error);
      if (this.isClosed && isFinal(error)) {
        setUnsaved(this, false);
        return;
      }
      this.timer ??= setTimeout(() => this.tryToSave(), RETRY_MILLISECONDS);
    });
  }

  private handleFailure(error: Error) {
    this.notify({ isSaved: this.isSaved(), error });
  }

  private notify(state: SaveState) {
    setUnsaved(this, !state.isSaved);
    if (!this.isClosed) this.settings.onState(state);
  }

  private isSaved(): boolean {
    return sendableUpdates(this.view.state).length === 0;
  }

  private async sendAll() {
    const { view, settings } = this;
    while (!this.isSaved()) {
      const updates = sendableUpdates(view.state).slice(0, MAX_CHANGES);
      const clientID = getClientID(view.state);
      try {
        await sendChanges(
          settings.address,
          clientID,
          getSyncedVersion(view.state),
          updates.map(({ changes }) => changes.toJSON()),
        );
      } catch (error) {
        const isConflict = error instanceof CloudError && error.status === 409;
        // others were first. If they were not, there is no room for it
        if (isConflict && (await this.fetchAll())) continue;
        throw error;
      }
      this.applyUpdates(updates.map(({ changes }) => ({ changes, clientID })));
    }
    this.notify({ isSaved: true });
  }

  /** Takes what the cloud has and the editor has not, and tells whether there was anything. */
  private async fetchAll(): Promise<boolean> {
    const since = getSyncedVersion(this.view.state);
    const updates = await this.fetchUpdates(since);
    if (updates.length === 0) return false;
    this.applyUpdates(updates);
    return true;
  }

  private async fetchUpdates(since: number): Promise<Update[]> {
    const { address } = this.settings;
    try {
      const changes = await getChanges(address, since);
      return changes.map(({ client_id, change }) => ({
        changes: ChangeSet.fromJSON(change),
        clientID: client_id,
      }));
    } catch (error) {
      const isForgotten = error instanceof CloudError && error.status === 410;
      if (!isForgotten) throw error;
      const { content, revision } = await getFile(address);
      if (revision <= since) throw error;
      return makeUpdates(this.synced, content, revision - since);
    }
  }

  /** Puts changes in the editor, which are the next ones at the cloud. */
  private applyUpdates(updates: Update[]) {
    this.view.dispatch(receiveUpdates(this.view.state, updates));
    for (const { changes } of updates) this.synced = changes.apply(this.synced);
  }
}

const SHARED_CONTENT = ViewPlugin.fromClass(SharedContent);

/** Connects an editor, which has the content of a file, to that file in the cloud. */
export function connectContent(
  address: FileAddress,
  { revision }: OpenFile,
  onState: Settings["onState"],
): Extension {
  return [
    collab({ startVersion: revision }),
    SHARED_CONTENT.of({ address, onState }),
    EditorState.changeFilter.of(({ newDoc, startState }) => {
      if (newDoc.length <= MAX_LENGTH) return true;
      const isSaved = sendableUpdates(startState).length === 0;
      onState({ isSaved, error: new Error("A file has at most 1 MiB") });
      return false;
    }),
  ];
}

/** Saves now what was typed in an editor, and not only in a second. */
export async function saveContent(view: EditorView) {
  await view.plugin(SHARED_CONTENT)?.save();
}

/** Waits until an editor has what the cloud has told of. */
export async function waitForContent(view: EditorView) {
  await view.plugin(SHARED_CONTENT)?.waitForOthers();
}

/** Makes as many updates of one text to another as there were, of which nobody knows any more what each was. */
function makeUpdates(before: Text, content: string, count: number): Update[] {
  const after = Text.of(content.split("\n"));
  const nothing = { changes: ChangeSet.empty(after.length), clientID: "" };
  const updates = new Array<Update>(count).fill(nothing);
  updates[0] = { changes: findDifference(before, after), clientID: "" };
  return updates;
}

/** Finds the part in which two texts differ. */
function findDifference(before: Text, after: Text): ChangeSet {
  const [old, next] = [before.toString(), after.toString()];
  const shorter = Math.min(old.length, next.length);
  let start = 0;
  while (start < shorter && old[start] === next[start]) start++;
  let end = 0;
  while (
    end < shorter - start &&
    old[old.length - 1 - end] === next[next.length - 1 - end]
  ) {
    end++;
  }
  const insert = after.slice(start, after.length - end);
  return ChangeSet.of(
    { from: start, to: before.length - end, insert },
    before.length,
  );
}

/** Whether the cloud will not take the same later either, as when the file is deleted. */
function isFinal(error: unknown): boolean {
  if (!(error instanceof CloudError)) return false;
  const { status } = error;
  return status >= 400 && status < 500 && !PASSING_STATUSES.includes(status);
}
