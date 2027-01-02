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

import type { EditorView } from "@codemirror/view";
import {
  createFile,
  FILE_ENDING,
  getFile,
  type ProjectFile,
} from "@/lib/api/files";
import { createJob, type Run } from "@/lib/api/jobs";
import { findFreePath, getCircuitName } from "@/lib/paths";
import { findIncludedFiles } from "@/lib/qasm/includes";
import { saveContent } from "@/lib/shared-file/content";
import type { RunSettings } from "./run-schema";

/** The files of a project, and the editors of those that are open. */
export interface Project {
  id: string;
  files: ProjectFile[];
  views: Map<string, EditorView>;
}

/**
 * Runs a file that is open in a new job, with the files that it includes.
 *
 * @returns the id of the job
 */
export async function runFile(
  project: Project,
  file: ProjectFile,
  settings: RunSettings,
): Promise<string> {
  const view = project.views.get(file.id)!;
  // what there is no room for is run all the same
  const isSaved = await saveContent(view).then(
    () => true,
    () => false,
  );
  const qasm = view.state.doc.toString();
  const run = {
    ...settings,
    name: getCircuitName(file.path),
    qasm,
    includes: await findIncludes(project, file.path, qasm),
  };
  return createJob(run, project.id, isSaved ? file.id : undefined);
}

/**
 * Makes what reads a file of a project by its path: as it is in its editor, or else in the cloud.
 *
 * @param getContent - asks the cloud for one
 */
export function makeFileReader(
  { files, views }: Omit<Project, "id">,
  getContent: (file: ProjectFile) => Promise<string>,
): (path: string) => Promise<string | undefined> {
  return async (path) => {
    const file = files.find((file) => file.path === path);
    if (!file) return undefined;
    return views.get(file.id)?.state.doc.toString() ?? getContent(file);
  };
}

/**
 * Keeps circuits as new files of a project, and what they include as far as no file is in its place.
 *
 * @returns a file for each circuit
 * @throws before any is there, if one would not be a file of a project
 */
export async function saveCircuits(
  projectId: string,
  runs: Run[],
  files: ProjectFile[],
): Promise<ProjectFile[]> {
  const planned: { path: string; text: string }[] = [];
  const circuitPaths: string[] = [];
  for (const { name, qasm, includes = {} } of runs) {
    const path = findFreePath(name, [...files, ...planned]);
    circuitPaths.push(path);
    planned.push({ path, text: qasm });
    const findText = async (_: string, name: string) => includes[name];
    for (const file of await findIncludedFiles(path, qasm, findText)) {
      if (!file.path.endsWith(FILE_ENDING)) {
        throw new Error(
          `“${file.name}” is included, and is no ${FILE_ENDING} file`,
        );
      }
      const taken = [...files, ...planned];
      if (!taken.some(({ path }) => path === file.path)) planned.push(file);
    }
  }

  const created = [];
  for (const { path, text } of planned) {
    created.push(await createFile(projectId, path, text));
  }
  return created.filter(({ path }) => circuitPaths.includes(path));
}

/** Reads the files that a circuit includes, as they are in the editors or else in the cloud. None if it includes none. */
async function findIncludes(
  project: Project,
  path: string,
  qasm: string,
): Promise<Run["includes"]> {
  const included = await findIncludedFiles(
    path,
    qasm,
    makeFileReader(project, async ({ id: fileId }) => {
      const { content } = await getFile({ projectId: project.id, fileId });
      return content;
    }),
  );
  if (included.length === 0) return undefined;
  return Object.fromEntries(included.map(({ name, text }) => [name, text]));
}
