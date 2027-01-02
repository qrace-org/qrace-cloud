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
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Span } from "@/lib/markdown";
import { drawCircuit } from "@/lib/qasm/draw-circuit";
import { LEVELS, type Tutorial, TUTORIALS } from "../tutorials";

const SERVER = createRequire(import.meta.url).resolve(
  "@qrace/language-server/server.wasm",
);

// the page fetches the language server from its cloud
beforeEach(() => {
  vi.stubGlobal("fetch", () => readFile(SERVER));
  return () => vi.unstubAllGlobals();
});

it("has tutorials for each level", () => {
  expect(new Set(TUTORIALS.map(({ level }) => level))).toEqual(new Set(LEVELS));
});

describe.each(TUTORIALS)("$id", (tutorial) => {
  it("shows each of its programs, and leads to what is there", () => {
    const addresses = findSpans(tutorial).flatMap((span) =>
      span.kind === "link" ? [span.address] : [],
    );
    const others = TUTORIALS.map(({ id }) => `../${id}/README.md`);
    const programs = Object.keys(tutorial.programs);

    expect(addresses).toEqual(expect.arrayContaining(programs));
    expect([...programs, ...others]).toEqual(expect.arrayContaining(addresses));
  });

  it("has nothing of Markdown that the page does not know", () => {
    const words = findSpans(tutorial).filter(({ kind }) => kind !== "code");
    const text = words.map(({ text }) => text).join("\n");
    expect(text).not.toMatch(/[*`#|<>]|\]\(|^\d+\. /m);
  });

  it("ends with ideas to try", () => {
    const headings = tutorial.blocks.filter(({ kind }) => kind === "heading");
    expect(headings.slice(-1)).toMatchObject([
      { spans: [{ text: "Ideas to try" }] },
    ]);
    expect(tutorial.blocks.slice(-1)).toMatchObject([{ kind: "list" }]);
  });

  it.each(Object.entries(tutorial.programs))(
    "has no mistake in %s",
    async (_name, qasm) => {
      const drawing = await drawCircuit(qasm, { isDark: false, width: 500 });
      if ("reason" in drawing)
        expect(drawing).toMatchObject({ isMistake: false });
    },
  );
});

function findSpans({ blocks }: Tutorial): Span[] {
  return blocks.flatMap((block) => {
    if (block.kind === "list") return block.items.flat();
    if (block.kind === "table") return block.rows.flat(2);
    return block.spans;
  });
}
