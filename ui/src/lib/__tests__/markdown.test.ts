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

import { expect, it } from "vitest";
import { parseMarkdown } from "../markdown";

it("reads headings, paragraphs, lists and tables, with what is in their lines", () => {
  const text = `## Run \`it\`

One line
goes **on** [here](there.md).

- first
  item
- second

| A | B |
| --- | --- |
| 1 | \`h q;\` |
`;

  expect(parseMarkdown(text)).toEqual([
    {
      kind: "heading",
      spans: [
        { kind: "text", text: "Run " },
        { kind: "code", text: "it" },
      ],
    },
    {
      kind: "paragraph",
      spans: [
        { kind: "text", text: "One line goes " },
        { kind: "strong", text: "on" },
        { kind: "text", text: " " },
        { kind: "link", text: "here", address: "there.md" },
        { kind: "text", text: "." },
      ],
    },
    {
      kind: "list",
      items: [
        [{ kind: "text", text: "first item" }],
        [{ kind: "text", text: "second" }],
      ],
    },
    {
      kind: "table",
      rows: [
        [[{ kind: "text", text: "A" }], [{ kind: "text", text: "B" }]],
        [[{ kind: "text", text: "1" }], [{ kind: "code", text: "h q;" }]],
      ],
    },
  ]);
});
