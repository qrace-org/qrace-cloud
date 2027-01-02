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

/** How an editor looks. The styles of the page do not reach it, as it is in a shadow root. */
export const EDITOR_THEME = EditorView.theme({
  "&": { height: "100%", fontSize: "13px" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "ui-monospace, Menlo, Consolas, monospace",
    lineHeight: "1.625",
  },
  ".cm-content": { caretColor: "hsl(var(--foreground))" },
  ".cm-cursor": { borderLeftColor: "hsl(var(--foreground))" },
  ".cm-gutters": {
    borderRight: "1px solid hsl(var(--border))",
    backgroundColor: "transparent",
    color: "hsl(var(--muted-foreground))",
  },
  ".cm-activeLine, .cm-activeLineGutter": {
    backgroundColor: "hsl(var(--muted) / 0.4)",
  },
  ".cm-tooltip": {
    border: "1px solid hsl(var(--border))",
    borderRadius: "6px",
    backgroundColor: "hsl(var(--popover))",
    color: "hsl(var(--popover-foreground))",
  },
  ".cm-tooltip-autocomplete > ul > li[aria-selected]": {
    backgroundColor: "hsl(var(--accent))",
    color: "hsl(var(--accent-foreground))",
  },
  // where a text is searched for
  ".cm-panels": {
    borderTop: "1px solid hsl(var(--border))",
    backgroundColor: "hsl(var(--popover))",
    color: "hsl(var(--popover-foreground))",
  },
  ".cm-textfield, .cm-button": {
    border: "1px solid hsl(var(--input))",
    borderRadius: "4px",
    background: "transparent",
  },
  ".cm-selectionBackground, &.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground":
    { backgroundColor: "hsl(var(--primary) / 0.25)" },
  // in place of a picture in the style, which the cloud's policy refuses
  ".cm-lint-marker-error": { content: "normal" },
  ".cm-lint-marker-error::before": {
    content: '"●"',
    color: "hsl(var(--destructive))",
  },
  ".cm-lintRange-error": {
    backgroundImage: "none",
    textDecoration: "underline wavy hsl(var(--destructive))",
  },
});
