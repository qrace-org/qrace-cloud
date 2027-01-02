import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { render, waitFor } from "@testing-library/react";
import { CompletionContext } from "@codemirror/autocomplete";
import { forEachDiagnostic } from "@codemirror/lint";
import { EditorState } from "@codemirror/state";
import { EditorView, runScopeHandlers } from "@codemirror/view";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { QasmEditor } from "../qasm-editor";
import { BELL_CIRCUIT, makeQasmCompletions } from "@/lib/qasm/language";

const SERVER = createRequire(import.meta.url).resolve(
  "@qrace/language-server/server.wasm",
);

describe("QasmEditor", () => {
  // the page fetches the language server from its cloud
  beforeEach(() => {
    vi.stubGlobal("fetch", () => readFile(SERVER));
    return () => vi.unstubAllGlobals();
  });

  it("reports what is typed", () => {
    const onChange = vi.fn();
    const view = renderEditor({ value: "", onChange });

    view.dispatch({ changes: { from: 0, insert: "h q[0];" } });

    expect(onChange).toHaveBeenCalledWith("h q[0];");
  });

  it("shows a new value, as when a past run is loaded", () => {
    const { rerender, container } = render(
      <QasmEditor value="x q[0];" onChange={() => {}} />,
    );

    rerender(<QasmEditor value={BELL_CIRCUIT} onChange={() => {}} />);

    expect(findView(container).state.doc.toString()).toBe(BELL_CIRCUIT);
  });

  it("runs on Mod-Enter", () => {
    const onRun = vi.fn();
    const view = renderEditor({ value: BELL_CIRCUIT, onRun });

    // Mod is Cmd on a Mac and Ctrl elsewhere, as CodeMirror reads the platform
    const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
    const isHandled = runScopeHandlers(
      view,
      new KeyboardEvent("keydown", {
        key: "Enter",
        ctrlKey: !isMac,
        metaKey: isMac,
      }),
      "editor",
    );

    expect(isHandled).toBe(true);
    expect(onRun).toHaveBeenCalledOnce();
  });

  it("marks an error from its line and column to the end of the line", async () => {
    const view = renderEditor({
      value: BELL_CIRCUIT,
      errors: [{ message: "missing ';' at 'cx'", line: 7, column: 3 }],
    });

    const line = view.state.doc.line(7);
    await waitFor(() =>
      expect(findMarks(view)).toEqual([
        { from: line.from + 2, to: line.to, message: "missing ';' at 'cx'" },
      ]),
    );
  });

  it("marks a name that the circuit does not declare, before it is run", async () => {
    const view = renderEditor({ value: "qubit q;\nhadamard q;" });

    await waitFor(() =>
      expect(findMarks(view)).toEqual([
        { from: 9, to: 17, message: "there is no gate named 'hadamard'" },
      ]),
    );
  });

  it("keeps what the language server marks when the errors of a run go", async () => {
    const props = { value: "qubit q;\nhadamard q;", onChange: () => {} };
    const { rerender, container } = render(
      <QasmEditor {...props} errors={[{ message: "no time is left" }]} />,
    );
    const view = findView(container);
    await waitFor(() => expect(findMarks(view)).toHaveLength(2));

    rerender(<QasmEditor {...props} />);

    await waitFor(() => expect(findMarks(view)).toHaveLength(1));
    expect(findMarks(view)[0].message).toMatch("hadamard");
  });

  it("keeps what the cloud marks when the language server finds nothing", async () => {
    const onChange = () => {};
    const { rerender, container } = render(
      <QasmEditor value="hadamard $9;" onChange={onChange} />,
    );
    const view = findView(container);
    await waitFor(() => expect(findMarks(view)).toHaveLength(1));
    view.dispatch({ changes: { from: 0, to: 8, insert: "h" } });

    const errors = [{ message: "the chip has no $9", line: 1, column: 3 }];
    rerender(<QasmEditor value="h $9;" onChange={onChange} errors={errors} />);

    await waitFor(() => expect(findMarks(view)[0].message).toMatch("no $9"));
    // it is told of a change half a second later
    await new Promise((resolve) => setTimeout(resolve, 700));
    expect(findMarks(view)).toHaveLength(1);
  });
});

describe("makeQasmCompletions", () => {
  it("offers the device's frames and its qubits", () => {
    const source = makeQasmCompletions(5, ["q12_drive"]);
    const state = EditorState.create({ doc: "c" });

    const result = source(new CompletionContext(state, 1, true));

    const labels = Object.fromEntries(
      (result?.options ?? []).map((option) => [option.label, option.detail]),
    );
    expect(labels["q12_drive"]).toBe("frame");
    expect(labels["qubit[5]"]).toBe("all qubits");
  });

  it("offers nothing unasked before a word is started", () => {
    const source = makeQasmCompletions(5, []);
    const state = EditorState.create({ doc: "h q[0]; " });

    expect(source(new CompletionContext(state, 8, false))).toBeNull();
  });
});

function renderEditor(props: Partial<Parameters<typeof QasmEditor>[0]>) {
  const { container } = render(
    <QasmEditor value="" onChange={() => {}} {...props} />,
  );
  return findView(container);
}

function findView(container: HTMLElement): EditorView {
  const { shadowRoot } = container.firstElementChild!;
  return EditorView.findFromDOM(shadowRoot!.querySelector(".cm-editor")!)!;
}

function findMarks(view: EditorView) {
  const marks: { from: number; to: number; message: string }[] = [];
  forEachDiagnostic(view.state, ({ message }, from, to) =>
    marks.push({ from, to, message }),
  );
  return marks;
}
