import { useEffect, useRef } from "react";
import { autocompletion } from "@codemirror/autocomplete";
import { syntaxHighlighting } from "@codemirror/language";
import {
  type Diagnostic,
  forEachDiagnostic,
  lintGutter,
  setDiagnostics,
} from "@codemirror/lint";
import { LSPPlugin, serverCompletionSource } from "@codemirror/lsp-client";
import {
  Compartment,
  EditorState,
  type Extension,
  Prec,
  type Text,
} from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import {
  QASM_HIGHLIGHT,
  QASM_LANGUAGE,
  makeQasmCompletions,
} from "@/lib/qasm/language";
import { EDITOR_THEME } from "@/lib/qasm/editor-theme";
import { loadLanguageServer } from "@/lib/qasm/language-server";
import { cn } from "@/lib/utils";

// shared, so that an editor given none keeps the same array between renders
const NO_FRAMES: string[] = [];
const NO_ERRORS: QasmError[] = [];
const NO_EXTENSION: Extension = [];
// tells the marks of the page from those of the language server
const PAGE = "page";

/**
 * An OpenQASM 3 editor: highlighting, completion for the device, errors at their line, and what
 * the language server knows of the circuit.
 *
 * The view is built once; props reach it through refs, and what changes with the device sits
 * in a Compartment, so the cursor and undo history survive. Mod-Enter runs the circuit, and Mod-S keeps a version.
 */
export function QasmEditor({
  initialValue,
  onRun,
  onSave,
  extension = NO_EXTENSION,
  onView,
  numberOfQubits = 0,
  frames = NO_FRAMES,
  errors = NO_ERRORS,
  label = "Circuit",
  className,
}: Props) {
  const hostRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const completionRef = useRef(new Compartment());
  const serverRef = useRef(new Compartment());
  const loadingRef = useRef(Promise.resolve());
  const onViewRef = useRef(onView);
  const onRunRef = useRef(onRun);
  const onSaveRef = useRef(onSave);
  onViewRef.current = onView;
  onRunRef.current = onRun;
  onSaveRef.current = onSave;

  useEffect(() => {
    const host = hostRef.current!;
    // in the page itself, the cloud's policy refuses the styles that the editor brings
    const root = host.shadowRoot ?? host.attachShadow({ mode: "open" });
    const view = new EditorView({
      parent: root,
      root,
      state: EditorState.create({
        doc: initialValue,
        extensions: [
          Prec.highest(
            keymap.of([
              {
                key: "Mod-Enter",
                run: () => {
                  onRunRef.current?.();
                  return true;
                },
              },
              {
                key: "Mod-s",
                run: () => {
                  onSaveRef.current?.();
                  return true;
                },
              },
            ]),
          ),
          basicSetup,
          EDITOR_THEME,
          QASM_LANGUAGE,
          syntaxHighlighting(QASM_HIGHLIGHT),
          completionRef.current.of(makeCompletion(numberOfQubits, frames)),
          serverRef.current.of([]),
          lintGutter(),
          EditorView.contentAttributes.of({ "aria-label": label }),
          extension,
        ],
      }),
    });
    viewRef.current = view;
    onViewRef.current?.(view);
    // the editor is there before the server is, and without it where it does not load
    loadingRef.current = loadLanguageServer().then(
      (server) => {
        if (viewRef.current !== view) return;
        view.dispatch({ effects: serverRef.current.reconfigure(server) });
      },
      (error) => console.warn("No language server:", error),
    );
    return () => {
      view.destroy();
      viewRef.current = null;
      onViewRef.current?.(null);
    };
    // built once: later props reach the view through refs and the effects below
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    viewRef.current?.dispatch({
      effects: completionRef.current.reconfigure(
        makeCompletion(numberOfQubits, frames),
      ),
    });
  }, [numberOfQubits, frames]);

  useEffect(() => {
    if (errors.length === 0) return;
    const view = viewRef.current!;
    const mark = (errors: QasmError[]) =>
      loadingRef.current.then(() => markErrors(view, errors));
    void mark(errors);
    return () => void mark([]);
  }, [errors]);

  return (
    <div
      ref={hostRef}
      className={cn(
        "min-h-0 overflow-hidden focus-within:ring-2 focus-within:ring-ring",
        className,
      )}
    />
  );
}

/** A problem in the circuit, from 1 like an editor counts lines and columns */
export interface QasmError {
  message: string;
  line?: number | null;
  column?: number | null;
}

function makeCompletion(numberOfQubits: number, frames: string[]) {
  return autocompletion({
    override: [
      makeQasmCompletions(numberOfQubits, frames),
      serverCompletionSource,
    ],
  });
}

/**
 * Marks errors in place of those marked before. What the language server marks stays, and a line that
 * it marks is not marked twice.
 */
async function markErrors(view: EditorView, errors: QasmError[]) {
  // the server marks what it is told of: told now, it does not replace these marks later
  const client = LSPPlugin.get(view)?.client;
  client?.sync();
  await client?.initializing;
  const { doc } = view.state;
  const marks: Diagnostic[] = [];
  forEachDiagnostic(view.state, (mark, from, to) => {
    if (mark.source !== PAGE) marks.push({ ...mark, from, to });
  });
  const markedLines = new Set(marks.map(({ from }) => doc.lineAt(from).number));
  for (const error of errors) {
    if (!markedLines.has(error.line ?? 0))
      marks.push(convertToDiagnostic(doc, error));
  }
  view.dispatch(setDiagnostics(view.state, marks));
}

function convertToDiagnostic(doc: Text, error: QasmError): Diagnostic {
  if (!error.line) {
    return makeDiagnostic(0, 0, error.message);
  }
  const line = doc.line(Math.min(Math.max(error.line, 1), doc.lines));
  const from = Math.min(
    line.from + Math.max((error.column ?? 1) - 1, 0),
    line.to,
  );
  return makeDiagnostic(from, line.to, error.message);
}

function makeDiagnostic(from: number, to: number, message: string): Diagnostic {
  return { from, to, severity: "error", source: PAGE, message };
}

interface Props {
  /** What is there at first. */
  initialValue: string;
  onRun?: () => void;
  onSave?: () => void;
  /** What else the editor can do, for as long as it is there. */
  extension?: Extension;
  /** Gets the view, to read and change what is in it, and null once it is gone. */
  onView?: (view: EditorView | null) => void;
  numberOfQubits?: number;
  frames?: string[];
  errors?: QasmError[];
  label?: string;
  className?: string;
}
