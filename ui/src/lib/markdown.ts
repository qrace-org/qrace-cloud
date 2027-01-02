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

/** A part of a line, in one look. */
export type Span =
  | { kind: "text" | "code" | "strong"; text: string }
  | { kind: "link"; text: string; address: string };

/** A part of a text, between two empty lines. */
export type Block =
  | { kind: "heading" | "paragraph"; spans: Span[] }
  | { kind: "list"; items: Span[][] }
  | { kind: "table"; rows: Span[][][] };

const SPAN = /`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)]+)\)/g;
const HEADING = /^## /;
const ITEM = /^- /m;
const TABLE_LINE = /^\|(?: -+ \|)+$/;

/**
 * Reads what the tutorials have of Markdown: headings of the second level, paragraphs, lists with `-`, tables, and in them
 * `code`, **strong words** and links. Whatever else there is stays as it is written.
 */
export function parseMarkdown(text: string): Block[] {
  return text
    .trim()
    .split(/\n{2,}/)
    .map(parseBlock);
}

function parseBlock(text: string): Block {
  if (HEADING.test(text))
    return { kind: "heading", spans: parseSpans(text.replace(HEADING, "")) };
  if (text.startsWith("- ")) {
    const items = text.split(ITEM).slice(1);
    return { kind: "list", items: items.map(parseSpans) };
  }
  if (text.startsWith("| ")) {
    const lines = text.split("\n").filter((line) => !TABLE_LINE.test(line));
    return {
      kind: "table",
      rows: lines.map((line) => line.slice(1, -1).split("|").map(parseSpans)),
    };
  }
  return { kind: "paragraph", spans: parseSpans(text) };
}

function parseSpans(text: string): Span[] {
  const line = text.replace(/\s+/g, " ").trim();
  const spans: Span[] = [];
  let end = 0;
  for (const match of line.matchAll(SPAN)) {
    const [whole, code, strong, link, address] = match;
    spans.push({ kind: "text", text: line.slice(end, match.index) });
    if (code) spans.push({ kind: "code", text: code });
    else if (strong) spans.push({ kind: "strong", text: strong });
    else spans.push({ kind: "link", text: link, address });
    end = match.index + whole.length;
  }
  spans.push({ kind: "text", text: line.slice(end) });
  return spans.filter(({ text }) => text);
}
