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

import { type Block, parseMarkdown } from "@/lib/markdown";
import { getFolder, getName } from "@/lib/paths";

export const LEVELS = ["beginner", "intermediate", "expert"] as const;
export type Level = (typeof LEVELS)[number];

/** A text to read beside the editor, with programs to try. */
export interface Tutorial {
  /** The name of its folder. */
  id: string;
  title: string;
  level: Level;
  blocks: Block[];
  /** The text of each of its programs, by the name of the file. */
  programs: Record<string, string>;
}

const FILES: Record<string, string> = import.meta.glob(
  "/tutorials/*/*.{md,qasm}",
  { query: "?raw", import: "default", eager: true },
);
const TEXT = "README.md";
const HEAD = /^---\nlevel: (\w+)\n---\n+# (.+)\n/;

/** All tutorials, in the order of their folders. */
export const TUTORIALS: Tutorial[] = Object.keys(FILES)
  .filter((path) => path.endsWith(`/${TEXT}`))
  .sort()
  .map(parseTutorial);

/** The tutorial in a folder, if there is still one. */
export function findTutorial(id: string | null): Tutorial | undefined {
  return TUTORIALS.find((tutorial) => tutorial.id === id);
}

function parseTutorial(path: string): Tutorial {
  const folder = path.slice(0, -TEXT.length);
  const text = FILES[path];
  const [head, level, title] = HEAD.exec(text) ?? [];
  if (!head || !LEVELS.includes(level as Level))
    throw new Error(`${path} does not begin with a level and a title`);
  const programs = Object.entries(FILES)
    .filter(([path]) => path.startsWith(folder) && !path.endsWith(TEXT))
    .map(([path, qasm]) => [path.slice(folder.length), qasm]);
  return {
    id: getName(getFolder(path)),
    title,
    level: level as Level,
    blocks: parseMarkdown(text.slice(head.length)),
    programs: Object.fromEntries(programs),
  };
}
