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

import { syntaxHighlighting } from "@codemirror/language";
import { MergeView } from "@codemirror/merge";
import { EditorState } from "@codemirror/state";
import { EditorView, lineNumbers } from "@codemirror/view";
import { useEffect, useRef } from "react";
import { EDITOR_THEME } from "@/lib/qasm/editor-theme";
import { QASM_HIGHLIGHT, QASM_LANGUAGE } from "@/lib/qasm/language";

const READER = [
  EDITOR_THEME,
  QASM_LANGUAGE,
  syntaxHighlighting(QASM_HIGHLIGHT),
  lineNumbers(),
  EditorView.lineWrapping,
  EditorView.editable.of(false),
  EditorState.readOnly.of(true),
];

/** Shows two circuits side by side, with what differs marked. */
export function Comparison({ before, after }: Props) {
  const hostRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const host = hostRef.current!;
    // as in the editor, for its styles
    const root = host.shadowRoot ?? host.attachShadow({ mode: "open" });
    const view = new MergeView({
      a: { doc: before, extensions: READER },
      b: { doc: after, extensions: READER },
      parent: root,
      root,
      collapseUnchanged: {},
    });
    return () => view.destroy();
  }, [before, after]);

  return (
    <div
      ref={hostRef}
      tabIndex={0}
      role="group"
      aria-label="Comparison"
      className="min-h-0 grow overflow-y-auto rounded-md border focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
    />
  );
}

interface Props {
  before: string;
  after: string;
}
