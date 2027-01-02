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

import init, { LanguageServer } from "@qrace/language-server";
import serverAddress from "@qrace/language-server/server.wasm?url";

const CIRCUIT = { uri: "file:///drawing.qasm" };
const SVG = "http://www.w3.org/2000/svg";
// all that a drawing is made of: what is not here, as a script or a link, is left out of the page
const ELEMENTS = ["svg", "g", "rect", "line", "path", "circle", "text"];
const ATTRIBUTES = [
  "cx",
  "cy",
  "d",
  "fill",
  "font-family",
  "font-size",
  "height",
  "r",
  "rx",
  "stroke",
  "stroke-dasharray",
  "stroke-width",
  "text-anchor",
  "transform",
  "viewBox",
  "width",
  "x",
  "x1",
  "x2",
  "y",
  "y1",
  "y2",
];

/** The circuit of a program, or the reason why there is none. */
export type Drawing =
  { svg: SVGElement } | { reason: string; isMistake: boolean };

export interface DrawingOptions {
  isDark: boolean;
  /** How many pixels a row has. A longer circuit goes on in the row below. */
  width: number;
}

/** Draws the circuit of a program in the page itself, by qrace's language server. */
export async function drawCircuit(
  qasm: string,
  { isDark, width }: DrawingOptions,
): Promise<Drawing> {
  await init({ module_or_path: serverAddress });
  const server = new LanguageServer();
  const opened = sendMessage(server, {
    method: "textDocument/didOpen",
    params: {
      textDocument: {
        ...CIRCUIT,
        languageId: "openqasm",
        version: 1,
        text: qasm,
      },
    },
  });
  const { diagnostics } = opened.params;
  const theme = isDark ? "dark" : "light";
  const answer = sendMessage(server, {
    id: 1,
    method: "qrace/draw",
    params: { textDocument: CIRCUIT, theme, width },
  });
  // it holds the program in memory that the browser does not clear itself
  server.free();
  const { svg, reason } = answer.result;
  if (svg === undefined) return { reason, isMistake: diagnostics.length > 0 };
  return { svg: parseDrawing(svg) };
}

/** Reads a drawing as an element for the page, which has nothing but shapes and words in it. */
export function parseDrawing(svg: string): SVGElement {
  // nothing of a document that is parsed is run or loaded
  const { documentElement } = new DOMParser().parseFromString(
    svg,
    "image/svg+xml",
  );
  if (documentElement.localName !== "svg") throw new Error("no drawing");
  const drawing = copyElement(documentElement);
  // the page has a background of its own
  const [surface] = drawing.children;
  if (surface?.getAttribute("width") === drawing.getAttribute("width"))
    surface.remove();
  return drawing;
}

/** Sends the server a message, and gives the one that it sends back. */
function sendMessage(server: LanguageServer, message: object) {
  const text = JSON.stringify({ jsonrpc: "2.0", ...message });
  return JSON.parse(server.receive(text)[0]);
}

function copyElement(element: Element): SVGElement {
  const copy = document.createElementNS(SVG, element.localName) as SVGElement;
  for (const name of ATTRIBUTES) {
    const value = element.getAttribute(name);
    if (value !== null) copy.setAttribute(name, value);
  }
  if (element.localName === "text") copy.textContent = element.textContent;
  else {
    for (const child of element.children) {
      if (ELEMENTS.includes(child.localName)) copy.append(copyElement(child));
    }
  }
  return copy;
}
