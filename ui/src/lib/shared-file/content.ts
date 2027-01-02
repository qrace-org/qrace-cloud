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
} from "@codemirror/collab";
import { ChangeSet, type Extension } from "@codemirror/state";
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
  type OpenFile,
  sendChanges,
} from "@/lib/api/files";

const SAVE_MILLISECONDS = 1000;
const RETRY_MILLISECONDS = 10_000;
// the most that the cloud takes at once
const MAX_CHANGES = 200;

/** How far the cloud has what is in an editor. */
export interface SaveState {
  isSaved: boolean;
  /** Why it could not be saved. It is tried again. */
  error?: Error;
  /** Whether the cloud has forgotten the changes since the file was opened, so that it has to be opened again. */
  isOutdated?: boolean;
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
  private readonly stopWatching: () => void;

  constructor(
    private readonly view: EditorView,
    private readonly settings: Settings,
  ) {
    this.stopWatching = watchFiles((event) => this.handleEvent(event));
    // what was written after the file was read and before this listened
    this.fetchSince(Infinity);
  }

  update({ docChanged }: ViewUpdate) {
    if (!docChanged || this.isSaved()) return;
    this.settings.onState({ isSaved: false });
    this.timer ??= setTimeout(() => this.tryToSave(), SAVE_MILLISECONDS);
  }

  destroy() {
    this.stopWatching();
    clearTimeout(this.timer);
    this.settings.onState = () => undefined;
    // what was typed last. A view that is closed still takes the answer
    void this.save().catch(() => undefined);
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
      this.timer ??= setTimeout(() => this.tryToSave(), RETRY_MILLISECONDS);
    });
  }

  private handleFailure(error: Error) {
    const isOutdated = error instanceof CloudError && error.status === 410;
    this.settings.onState({ isSaved: this.isSaved(), error, isOutdated });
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
      const taken = updates.map(({ changes }) => ({ changes, clientID }));
      view.dispatch(receiveUpdates(view.state, taken));
    }
    settings.onState({ isSaved: true });
  }

  /** Takes what the cloud has and the editor has not, and tells whether there was anything. */
  private async fetchAll(): Promise<boolean> {
    const { view, settings } = this;
    const since = getSyncedVersion(view.state);
    const changes = await getChanges(settings.address, since);
    const updates = changes.map(({ client_id, change }) => ({
      changes: ChangeSet.fromJSON(change),
      clientID: client_id,
    }));
    if (updates.length === 0) return false;
    view.dispatch(receiveUpdates(view.state, updates));
    return true;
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
