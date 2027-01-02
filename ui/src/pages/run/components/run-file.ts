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
import { createFile, getFile, type ProjectFile } from "@/lib/api/files";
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
 * Keeps circuits as new files of a project, and what they include as far as no file is in its place.
 *
 * @returns a file for each circuit
 */
export async function saveCircuits(
  projectId: string,
  runs: Run[],
  files: ProjectFile[],
): Promise<ProjectFile[]> {
  const all = [...files];
  const kept = [];
  for (const { name, qasm, includes = {} } of runs) {
    const file = await createFile(projectId, findFreePath(name, all), qasm);
    kept.push(file);
    all.push(file);
    const findText = async (_: string, name: string) => includes[name];
    for (const { path, text } of await findIncludedFiles(
      file.path,
      qasm,
      findText,
    )) {
      if (all.some((other) => other.path === path)) continue;
      all.push(await createFile(projectId, path, text));
    }
  }
  return kept;
}

/** Reads the files that a circuit includes, as they are in the editors or else in the cloud. None if it includes none. */
async function findIncludes(
  { id: projectId, files, views }: Project,
  path: string,
  qasm: string,
): Promise<Run["includes"]> {
  const included = await findIncludedFiles(path, qasm, async (path) => {
    const fileId = files.find((file) => file.path === path)?.id;
    if (!fileId) return undefined;
    const open = views.get(fileId)?.state.doc.toString();
    return open ?? (await getFile({ projectId, fileId })).content;
  });
  if (included.length === 0) return undefined;
  return Object.fromEntries(included.map(({ name, text }) => [name, text]));
}
