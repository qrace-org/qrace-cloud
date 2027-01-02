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

import { getClientID } from "@codemirror/collab";
import {
  type Extension,
  type Range,
  StateEffect,
  StateField,
  type Text,
} from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  type PluginValue,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { type FileEvent, watchFiles } from "@/lib/api/events";
import { type FileAddress, type Selection, sendCursor } from "@/lib/api/files";
import { saveContent, waitForContent } from "./content";

const SEND_MILLISECONDS = 300;
// who is silent for longer than this has gone without a word, as a computer that sleeps does
const SILENCE_MILLISECONDS = 70_000;
const REMINDER_MILLISECONDS = 30_000;
const NUMBER_OF_COLOURS = 3;

/** Where somebody else writes. */
interface Cursor {
  /** The name of their open page. One person may have several. */
  clientId: string;
  email: string;
  selection: Selection;
  seenAt: number;
}

const showCursor = StateEffect.define<Cursor>();
const removeCursors = StateEffect.define<string[]>();

const CURSORS = StateField.define<Cursor[]>({
  create: () => [],
  update(before, { effects, changes }) {
    let cursors = changes.empty
      ? before
      : before.map((cursor) => ({
          ...cursor,
          selection: {
            anchor: changes.mapPos(cursor.selection.anchor),
            head: changes.mapPos(cursor.selection.head),
          },
        }));
    for (const effect of effects) {
      if (effect.is(showCursor)) {
        const others = cursors.filter(
          ({ clientId }) => clientId !== effect.value.clientId,
        );
        cursors = [...others, effect.value];
      } else if (effect.is(removeCursors)) {
        cursors = cursors.filter(
          ({ clientId }) => !effect.value.includes(clientId),
        );
      }
    }
    return cursors;
  },
  provide: (field) =>
    EditorView.decorations.from(
      field,
      (cursors) => (view) => makeDecorations(cursors, view.state.doc),
    ),
});

const CURSOR_THEME = EditorView.baseTheme({
  ".cm-other-cursor": {
    position: "relative",
    marginLeft: "-1px",
    borderLeft: "2px solid var(--cursor)",
  },
  ".cm-other-name": {
    position: "absolute",
    bottom: "100%",
    left: "-2px",
    zIndex: 1,
    padding: "0 4px",
    borderRadius: "3px",
    backgroundColor: "var(--cursor)",
    color: "hsl(var(--background))",
    fontFamily: "sans-serif",
    fontSize: "10px",
    lineHeight: "14px",
    whiteSpace: "nowrap",
    pointerEvents: "none",
  },
  // above the first line there is no room
  ".cm-line:first-child .cm-other-name": { bottom: "auto", top: "100%" },
  ".cm-other-selection": {
    backgroundColor: "color-mix(in srgb, var(--cursor) 25%, transparent)",
  },
  ".cm-other-1": { "--cursor": "hsl(var(--chart-1))" },
  ".cm-other-2": { "--cursor": "hsl(var(--chart-2))" },
  ".cm-other-3": { "--cursor": "hsl(var(--chart-3))" },
});

/** Tells the others where one's cursor is, and shows theirs. */
class SharedCursors implements PluginValue {
  private timer?: ReturnType<typeof setTimeout>;
  private readonly reminder: ReturnType<typeof setInterval>;
  private readonly stopWatching: () => void;

  constructor(
    private readonly view: EditorView,
    private readonly address: FileAddress,
  ) {
    this.stopWatching = watchFiles((event) => void this.handleEvent(event));
    this.reminder = setInterval(() => this.refresh(), REMINDER_MILLISECONDS);
    void this.send(view.state.selection.main);
  }

  update({ selectionSet, docChanged, state }: ViewUpdate) {
    const isAlone = state.field(CURSORS).length === 0;
    if (isAlone || !(selectionSet || docChanged)) return;
    this.timer ??= setTimeout(() => this.sendPlace(), SEND_MILLISECONDS);
  }

  destroy() {
    this.stopWatching();
    clearInterval(this.reminder);
    clearTimeout(this.timer);
    void this.send();
  }

  private async sendPlace() {
    this.timer = undefined;
    // the place is one in the text that the others have
    await saveContent(this.view).catch(() => undefined);
    await this.send(this.view.state.selection.main);
  }

  /** Sends a cursor. One that does not arrive is followed by another. */
  private async send(selection?: Selection) {
    const clientId = getClientID(this.view.state);
    const place = selection && {
      anchor: selection.anchor,
      head: selection.head,
    };
    await sendCursor(this.address, clientId, place).catch(() => undefined);
  }

  private refresh() {
    const silent = this.view.state
      .field(CURSORS)
      .filter(({ seenAt }) => Date.now() - seenAt > SILENCE_MILLISECONDS)
      .map(({ clientId }) => clientId);
    if (silent.length > 0) {
      this.view.dispatch({ effects: removeCursors.of(silent) });
    }
    if (!document.hidden) void this.send(this.view.state.selection.main);
  }

  private async handleEvent(event: FileEvent) {
    const { view } = this;
    if (event.kind !== "cursor" || event.file_id !== this.address.fileId)
      return;
    const { client_id: clientId, email, selection } = event;
    if (clientId === getClientID(view.state)) return;
    if (!selection) {
      view.dispatch({ effects: removeCursors.of([clientId]) });
      return;
    }
    const isNew = !view.state
      .field(CURSORS)
      .some((cursor) => cursor.clientId === clientId);
    await waitForContent(view);
    view.dispatch({
      effects: showCursor.of({
        clientId,
        email,
        selection,
        seenAt: Date.now(),
      }),
    });
    // they do not know of this one yet
    if (isNew) await this.send(view.state.selection.main);
  }
}

const SHARED_CURSORS = ViewPlugin.fromClass(SharedCursors);

/** Shows in an editor where others write in the same file, and tells them where one writes. It needs `connectContent`. */
export function connectCursors(address: FileAddress): Extension {
  return [CURSORS, CURSOR_THEME, SHARED_CURSORS.of(address)];
}

/** The line of a cursor, with the name of whose it is. */
class CursorWidget extends WidgetType {
  constructor(
    private readonly name: string,
    private readonly colour: string,
  ) {
    super();
  }

  eq(other: CursorWidget): boolean {
    return other.name === this.name && other.colour === this.colour;
  }

  toDOM(): HTMLElement {
    const line = document.createElement("span");
    line.className = `cm-other-cursor ${this.colour}`;
    const name = document.createElement("span");
    name.className = "cm-other-name";
    name.textContent = this.name;
    line.append(name);
    return line;
  }
}

function makeDecorations(cursors: Cursor[], doc: Text): DecorationSet {
  const ranges: Range<Decoration>[] = [];
  for (const { clientId, email, selection } of cursors) {
    const colour = `cm-other-${chooseColour(clientId)}`;
    const head = Math.min(selection.head, doc.length);
    const anchor = Math.min(selection.anchor, doc.length);
    const [from, to] = [Math.min(anchor, head), Math.max(anchor, head)];
    if (from < to) {
      const mark = Decoration.mark({ class: `cm-other-selection ${colour}` });
      ranges.push(mark.range(from, to));
    }
    const widget = new CursorWidget(email.split("@")[0], colour);
    ranges.push(Decoration.widget({ widget, side: 1 }).range(head));
  }
  return Decoration.set(ranges, true);
}

/** Chooses a colour for an open page, which is the same for everyone who sees it. */
function chooseColour(clientId: string): number {
  const sum = [...clientId].reduce(
    (sum, letter) => sum + letter.charCodeAt(0),
    0,
  );
  return (sum % NUMBER_OF_COLOURS) + 1;
}
