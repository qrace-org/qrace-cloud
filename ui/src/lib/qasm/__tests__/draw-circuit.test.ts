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
import { beforeEach, expect, it, vi } from "vitest";
import { drawCircuit, parseDrawing } from "../draw-circuit";

const SERVER = createRequire(import.meta.url).resolve(
  "@qrace/language-server/server.wasm",
);
const OPTIONS = { isDark: false, width: 600 };

// the page fetches the language server from its cloud
beforeEach(() => {
  vi.stubGlobal("fetch", () => readFile(SERVER));
  return () => vi.unstubAllGlobals();
});

it("draws the gates of a circuit, for a light page or a dark one", async () => {
  const qasm = "qubit[2] pair; h pair[0]; cx pair[0], pair[1];";

  const light = await draw(qasm);
  const dark = await draw(qasm, { ...OPTIONS, isDark: true });

  const words = [...light.querySelectorAll("text")].map(
    (text) => text.textContent,
  );
  expect(words).toEqual(["pair_0", "pair_1", "H"]);
  expect(light.getAttribute("viewBox")).toMatch(/^0 0 /);
  expect(light.firstElementChild!.localName).toBe("text");
  expect(dark.outerHTML).not.toBe(light.outerHTML);
});

it("goes on in a row below where a row is as wide as the page", async () => {
  const qasm = "qubit q; for int i in [1:40] { h q; }";

  const wide = await draw(qasm, { ...OPTIONS, width: 4000 });
  const narrow = await draw(qasm, { ...OPTIONS, width: 300 });

  expect(Number(narrow.getAttribute("width"))).toBeLessThanOrEqual(300);
  expect(Number(narrow.getAttribute("height"))).toBeGreaterThan(
    Number(wide.getAttribute("height")),
  );
});

it("says why there is no circuit, and whether that is a mistake", async () => {
  expect(await drawCircuit("qubit q;", OPTIONS)).toEqual({
    reason: "there are no gates to draw",
    isMistake: false,
  });
  expect(await drawCircuit("qubit q;\nhadamard q;", OPTIONS)).toEqual({
    reason: "line 2: there is no gate named 'hadamard'",
    isMistake: true,
  });
});

it("leaves out of the page what is no shape and no word", () => {
  const name = "&lt;img src=x onerror=alert(1)&gt;";
  const svg = parseDrawing(
    `<svg xmlns="http://www.w3.org/2000/svg" width="9" onload="alert(1)">
      <script>alert(1)</script>
      <foreignObject><body xmlns="http://www.w3.org/1999/xhtml"><img src="x" onerror="alert(1)"/></body></foreignObject>
      <a href="javascript:alert(1)"><text>link</text></a>
      <rect width="3" style="fill: url(//elsewhere.example)" onclick="alert(1)"/>
      <text x="1">${name}<script>alert(1)</script></text>
    </svg>`,
  );

  const elements = [svg, ...svg.querySelectorAll("*")];
  expect(elements.map(({ localName }) => localName)).toEqual([
    "svg",
    "rect",
    "text",
  ]);
  const attributes = elements.flatMap((element) => element.getAttributeNames());
  expect(attributes).toEqual(["width", "width", "x"]);
  expect(svg.textContent).toMatch("<img src=x onerror=alert(1)>");
});

it("takes nothing but a drawing", () => {
  expect(() => parseDrawing("<p>no drawing</p>")).toThrow();
});

async function draw(qasm: string, options = OPTIONS): Promise<SVGElement> {
  const drawing = await drawCircuit(qasm, options);
  if (!("svg" in drawing)) throw new Error(drawing.reason);
  return drawing.svg;
}
