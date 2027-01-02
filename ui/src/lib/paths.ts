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

import { FILE_ENDING } from "@/lib/api/files";

/** A folder with what is in it, as a list of files shows it. */
export interface Folder<File> {
  name: string;
  path: string;
  folders: Folder<File>[];
  files: File[];
}

/** The name of a file or a folder, which is the last part of its path. */
export function getName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** The folder that a path is in, or nothing if it is in none. */
export function getFolder(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf("/"), 0));
}

/** Where a path leads from a folder, as `../lib/gates.qasm` does from `pairs`. Nothing if it leads out of the project. */
export function resolvePath(folder: string, path: string): string | undefined {
  const parts = folder ? folder.split("/") : [];
  for (const part of path.split("/")) {
    if (part === "..") {
      if (parts.pop() === undefined) return undefined;
    } else if (part !== ".") parts.push(part);
  }
  return parts.join("/");
}

/** The name of a circuit: that of its file, without what says that it is one. */
export function getCircuitName(path: string): string {
  const name = getName(path);
  return name.endsWith(FILE_ENDING) ? name.slice(0, -FILE_ENDING.length) : name;
}

/** Puts the end of a circuit's file at a path, unless it has it. */
export function addEnding(path: string): string {
  return path.endsWith(FILE_ENDING) ? path : path + FILE_ENDING;
}

/** Finds a path that no file has: the given one, or the same with a number. */
export function findFreePath(path: string, files: { path: string }[]): string {
  const taken = new Set(files.map(({ path }) => path));
  const start = addEnding(path).slice(0, -FILE_ENDING.length);
  let free = start + FILE_ENDING;
  for (let number = 2; taken.has(free); number++) {
    free = `${start}-${number}${FILE_ENDING}`;
  }
  return free;
}

/** Puts files, which come by path, into the folders that their paths name. */
export function makeTree<File extends { path: string }>(
  files: File[],
): Folder<File> {
  const root: Folder<File> = { name: "", path: "", folders: [], files: [] };
  for (const file of files)
    findFolder(root, getFolder(file.path)).files.push(file);
  return root;
}

function findFolder<File>(root: Folder<File>, path: string): Folder<File> {
  if (!path) return root;
  const parent = findFolder(root, getFolder(path));
  const found = parent.folders.find((folder) => folder.path === path);
  if (found) return found;
  const folder = { name: getName(path), path, folders: [], files: [] };
  parent.folders.push(folder);
  return folder;
}
