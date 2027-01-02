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

import { getFolder, resolvePath } from "@/lib/paths";

/** What every chip knows without a file. */
const LIBRARIES = ["stdgates.inc", "qelib1.inc"];
// or a comment, in which none is
const INCLUDE = /\/\/.*|\/\*[^]*?\*\/|\binclude\s+["']([^"']+)["']\s*;/g;

// what of a file draws nothing, and ends where its line does
const COMMENT = /\/\/.*|\/\*[^]*?\*\//g;
const ANNOTATION = /^\s*(?:@|#?pragma\b).*$/gm;
const VERSION = /^\s*OPENQASM\s[^;]*;/;

/** A file that a circuit includes, or that one of its files does. */
export interface IncludedFile {
  /** As it is written after `include`. */
  name: string;
  /** Where that is, seen from the file that includes it. */
  path: string;
  text: string;
}

/** The names of the files that a circuit includes itself, but for the libraries of gates. */
export function findIncludedNames(qasm: string): string[] {
  const names = [...qasm.matchAll(INCLUDE)].map(([, name]) => name);
  return [...new Set(names)].filter(
    (name) => name && !LIBRARIES.includes(name),
  );
}

/**
 * Puts files in place of each `include` of a circuit, to draw it as one. Each comes on one line, so that those after it
 * keep their numbers, and once, as it would declare everything again.
 */
export function insertIncludedFiles(
  qasm: string,
  files: IncludedFile[],
): string {
  const texts = new Map(files.map(({ name, text }) => [name, text]));
  const inserted = new Set<string>();

  function insert(qasm: string): string {
    return qasm.replace(INCLUDE, (statement, name) => {
      const text = texts.get(name);
      if (text === undefined) return statement;
      if (inserted.has(name)) return "";
      inserted.add(name);
      return insert(joinLines(text));
    });
  }
  return insert(qasm);
}

/**
 * Finds the files that a circuit needs, also those that its files include. Those that are not there are left out: the chip
 * says where they are missing.
 *
 * @param path - where the circuit is
 * @param qasm - the circuit
 * @param readFile - reads a file, if it is there
 * @throws if one name stands for two files, as a chip gets them by name
 */
export async function findIncludedFiles(
  path: string,
  qasm: string,
  readFile: (path: string, name: string) => Promise<string | undefined>,
): Promise<IncludedFile[]> {
  const found = new Map<string, IncludedFile>();
  const unread = [{ path, text: qasm }];
  for (const { path, text } of unread) {
    for (const name of findIncludedNames(text)) {
      const target = resolvePath(getFolder(path), name);
      if (!target) continue;
      const known = found.get(name);
      if (known && known.path !== target) {
        throw new Error(
          `“${name}” is included for both ${known.path} and ${target}: rename one of them`,
        );
      }
      if (known) continue;
      const text = await readFile(target, name);
      if (text === undefined) continue;
      const file = { name, path: target, text };
      found.set(name, file);
      unread.push(file);
    }
  }
  return [...found.values()];
}

/** Writes a file as the part of another program that it is, on one line. */
function joinLines(qasm: string): string {
  return qasm
    .replace(COMMENT, " ")
    .replace(ANNOTATION, "")
    .replace(VERSION, "")
    .replace(/\s+/g, " ");
}
