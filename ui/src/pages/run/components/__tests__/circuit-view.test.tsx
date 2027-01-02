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

import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { Text } from "@codemirror/state";
import { LanguageServer } from "@qrace/language-server";
import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import type { FileEvent } from "@/lib/api/events";
import type { ProjectFile } from "@/lib/api/files";
import { useAppStore } from "@/lib/app-state";
import { CircuitView } from "../circuit-view";

const SERVER = createRequire(import.meta.url).resolve(
  "@qrace/language-server/server.wasm",
);
const FILES: Record<string, string> = {
  "lib/flip.qasm": "// turns it\ngate flip a { x a; }",
};
const WIDTH = 500;
const ALL_FILES: ProjectFile[] = [];
const texts = new Map<string, Text>();
const { listeners } = vi.hoisted(() => ({
  listeners: new Set<(event: FileEvent) => void>(),
}));

vi.mock("@/lib/api/events", () => ({
  watchFiles(listener: (event: FileEvent) => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
}));

beforeEach(() => {
  // the page fetches the language server from its cloud
  vi.stubGlobal("fetch", () => readFile(SERVER));
  vi.stubGlobal("ResizeObserver", WideObserver);
  useAppStore.setState({ isDark: false });
  return () => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  };
});

it("draws a file, and again as it changes", async () => {
  const { rerender } = render(showFile("qubit q; h q;"));
  const image = await screen.findByRole("img", { name: "flip.qasm" });
  expect(findWords(image)).toContain("H");

  rerender(showFile("qubit q; z q;"));

  await waitFor(() => expect(findWords(image)).toContain("Z"));
  expect(findWords(image)).not.toContain("H");
});

it("keeps the last circuit while there is a mistake, also in the dark", async () => {
  const { rerender } = render(showFile("qubit q; h q;"));
  const image = await screen.findByRole("img");
  const light = image.innerHTML;

  rerender(showFile("qubit q; h q; cx q"));

  await waitFor(() => expect(image).toHaveClass("opacity-40"));
  expect(image).toHaveAccessibleName("flip.qasm, outdated");
  expect(image.innerHTML).toBe(light);
  useAppStore.setState({ isDark: true });
  await waitFor(() => expect(image.innerHTML).not.toBe(light));
  expect(image).toHaveClass("opacity-40");
  expect(findWords(image)).toContain("H");

  rerender(showFile("qubit q; h q; z q;"));
  await waitFor(() => expect(image).not.toHaveClass("opacity-40"));
});

it("says why there is no circuit, in place of the last one", async () => {
  const { rerender } = render(showFile("qubit q; h q;"));
  await screen.findByRole("img");

  rerender(showFile("qubit q; bit c = measure q;\nwhile (c) { x q; }"));

  expect(await screen.findByText(/^line 2: this reads a bit/)).toBeVisible();
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
});

it("keeps no circuit that was deleted", async () => {
  const { rerender } = render(showFile("qubit q; h q;"));
  await screen.findByRole("img");
  rerender(showFile("qubit q;"));
  expect(await screen.findByText("there are no gates to draw")).toBeVisible();

  rerender(showFile("qubit q; x"));

  expect(await screen.findByText(/^line 1: /)).toBeVisible();
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
});

it("waits for a pause in typing, also before there is a circuit", async () => {
  const { rerender } = render(showFile("qubit q;"));
  const status = screen.getByRole("status");
  await waitFor(() => expect(status).toHaveTextContent("there are no gates"));

  rerender(showFile("qubit q; h"));
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(status).toHaveTextContent("there are no gates");

  await waitFor(() => expect(status).toHaveTextContent("line 1: "));
});

it("draws again once another file changes that it includes", async () => {
  const qasm = 'include "lib/flip.qasm"; qubit q; flip q;';
  const files = { ...FILES };
  render(showFile(qasm, "flip.qasm", files));
  expect(findWords(await screen.findByRole("img"))).toContain("X");

  files["lib/flip.qasm"] = "gate flip a { z a; }";
  act(() => tellOfChange("5"));
  await new Promise((resolve) => setTimeout(resolve, 400));
  // it was the file itself, whose text the editor gives
  expect(findWords(screen.getByRole("img"))).toContain("X");
  act(() => tellOfChange("6"));

  await waitFor(() =>
    expect(findWords(screen.getByRole("img"))).toContain("Z"),
  );
});

it("draws once a file is there that was missing", async () => {
  const qasm = 'include "lib/flip.qasm"; qubit q; flip q;';
  const { rerender } = render(showFile(qasm, "flip.qasm", {}));
  expect(await screen.findByRole("alert")).toBeVisible();

  rerender(showFile(qasm, "flip.qasm", FILES, [...ALL_FILES]));

  expect(await screen.findByRole("img")).toBeVisible();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

it("says what the mistake is if there was no circuit yet", async () => {
  render(showFile("qubit q;\nhadamard q;"));

  const reason = "line 2: there is no gate named 'hadamard'";
  expect(await screen.findByText(reason)).toBeVisible();
});

it("draws a file with another that it includes, or says that it is not there", async () => {
  const { rerender } = render(
    showFile('include "lib/flip.qasm"; qubit q; flip q;'),
  );
  expect(findWords(await screen.findByRole("img"))).toContain("X");

  rerender(showFile('include "lib/flop.qasm"; qubit q; flop q;'));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "“lib/flop.qasm” is not there",
  );
  const image = screen.getByRole("img");
  expect(image).toHaveClass("opacity-40");
  const light = image.innerHTML;
  useAppStore.setState({ isDark: true });
  await waitFor(() => expect(image.innerHTML).not.toBe(light));
});

it("shows a name that looks like markup as the words that it is", async () => {
  const name = "<img src=x onerror=alert(1)>.qasm";
  const { container } = render(
    showFile(`include "${name}"; qubit q; h q;`, name),
  );

  expect(await screen.findByRole("alert")).toHaveTextContent(name);
  expect(container.querySelector("img, script")).toBeNull();
});

it("says so if circuits cannot be drawn any more", async () => {
  const { rerender } = render(showFile("qubit q; h q;"));
  await screen.findByRole("img");
  vi.spyOn(LanguageServer.prototype, "receive").mockImplementation(() => {
    throw new Error("unreachable");
  });

  rerender(showFile("qubit q; z q;"));

  expect(await screen.findByRole("alert")).toHaveTextContent("unreachable");
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
});

/** Tells of one size, as the browser does of a part of the page. */
class WideObserver {
  constructor(private callback: ResizeObserverCallback) {}
  observe() {
    const entry = { contentRect: { width: WIDTH, height: 0, top: 0, left: 0 } };
    this.callback([entry as ResizeObserverEntry], this);
  }
  unobserve() {}
  disconnect() {}
}

function tellOfChange(id: string) {
  const event = { kind: "file", project_id: "1", id, revision: 2 } as FileEvent;
  listeners.forEach((tell) => tell(event));
}

function showFile(
  qasm: string,
  path = "flip.qasm",
  files = FILES,
  allFiles = ALL_FILES,
) {
  const readFile = async (path: string) => files[path];
  return (
    <CircuitView
      file={{ id: "5", path } as ProjectFile}
      doc={makeText(qasm)}
      allFiles={allFiles}
      readFile={readFile}
    />
  );
}

/** Gives the same text for the same words, as an editor does until it is changed. */
function makeText(qasm: string): Text {
  if (!texts.has(qasm)) texts.set(qasm, Text.of(qasm.split("\n")));
  return texts.get(qasm)!;
}

/** What is written in a drawing. */
function findWords(image: HTMLElement): (string | null)[] {
  return [...image.querySelectorAll("text")].map((text) => text.textContent);
}
