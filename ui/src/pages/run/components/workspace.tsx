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
import { zodResolver } from "@hookform/resolvers/zod";
import {
  useMutation,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useForm } from "react-hook-form";
import { useLocation, useSearchParams } from "react-router-dom";
import type { Device } from "@/lib/api/devices";
import { createFile, getFilesQuery, type ProjectFile } from "@/lib/api/files";
import { createJob, type Run } from "@/lib/api/jobs";
import { findFreePath, getCircuitName } from "@/lib/paths";
import { saveContent } from "@/lib/shared-file/content";
import { useOpenFiles, useRunPageStore } from "../run-page-state";
import { EditorArea } from "./editor-area";
import { FileList } from "./file-list";
import { History } from "./history";
import { RUN_SCHEMA, type RunSettings } from "./run-schema";
import { Toolbar } from "./toolbar";
import { WorkspaceLayout } from "./workspace-layout";
import { WorkspacePanel } from "./workspace-panel";

/** The files of a project, those that are open, and the jobs that they were run in. */
export function Workspace({ projectId, chips }: Props) {
  const queryClient = useQueryClient();
  const { data } = useSuspenseQuery(getFilesQuery(projectId));
  const { openFile, setRun, showInPanel } = useRunPageStore();
  const { ids, activeId } = useOpenFiles(projectId);
  const [searchParams, setSearchParams] = useSearchParams();
  const jobId = searchParams.get("job");
  const { key: visit } = useLocation();
  const form = useForm({
    resolver: zodResolver(RUN_SCHEMA),
    defaultValues: getFirstSettings(chips),
  });
  const [isSavingVersion, setIsSavingVersion] = useState(false);
  const views = useRef(new Map<string, EditorView>());

  useEffect(() => () => setRun(form.getValues()), [form, setRun]);
  // also when one chooses the same job again
  useEffect(() => {
    if (jobId) showInPanel("results");
  }, [jobId, visit, showInPanel]);

  const openFiles = ids
    .map((id) => data.files.find((file) => file.id === id))
    .filter((file): file is ProjectFile => !!file);
  const activeFile =
    openFiles.find(({ id }) => id === activeId) ?? openFiles[0];

  const running = useMutation({
    mutationFn: ({ file, settings }: FileRun) =>
      runFile(projectId, file, views.current.get(file.id)!, settings),
    onSettled: () =>
      Promise.all([
        // a job that its chip refused is there too
        queryClient.invalidateQueries({ queryKey: ["jobs"] }),
        queryClient.invalidateQueries({ queryKey: ["files", projectId] }),
      ]),
  });
  const run = form.handleSubmit((settings) => {
    const isReady = activeFile && views.current.has(activeFile.id);
    if (!isReady || running.isPending) return;
    // not in the mutation, which would lead back here from another page
    running.mutate(
      { file: activeFile, settings },
      { onSuccess: (id) => setSearchParams({ job: id }) },
    );
  });

  /** Keeps circuits as new files, and opens the first. */
  async function handleKeep(runs: Run[]) {
    const files = [...data.files];
    for (const { name, qasm } of runs) {
      const path = findFreePath(name, files);
      files.push(await createFile(projectId, path, qasm));
    }
    await queryClient.invalidateQueries({ queryKey: ["files", projectId] });
    openFile(projectId, files[data.files.length].id);
    form.reset({ chip: runs[0].chip, shots: runs[0].shots });
  }

  return (
    <WorkspaceLayout
      toolbar={
        <Toolbar
          form={form}
          chips={chips}
          onRun={run}
          isRunning={running.isPending}
          isFileOpen={!!activeFile}
          getCircuit={() =>
            views.current.get(activeFile!.id)?.state.doc.toString() ?? ""
          }
        />
      }
      side={
        <div className="flex h-full flex-col">
          <div className="min-h-0 grow">
            <FileList
              projectId={projectId}
              list={data}
              activeId={activeFile?.id}
            />
          </div>
          {activeFile && (
            <div className="flex max-h-[50%] shrink-0 flex-col border-t">
              <History
                key={activeFile.id}
                address={{ projectId, fileId: activeFile.id }}
                getView={() => views.current.get(activeFile.id)}
                isSaving={isSavingVersion}
                onIsSavingChange={setIsSavingVersion}
              />
            </div>
          )}
        </div>
      }
      editor={
        <EditorArea
          projectId={projectId}
          files={openFiles}
          activeFile={activeFile}
          chip={chips.find(({ name }) => name === form.watch("chip"))}
          onView={(id, view) =>
            view ? views.current.set(id, view) : views.current.delete(id)
          }
          onRun={run}
          onSave={() => setIsSavingVersion(true)}
          failure={
            running.error && {
              fileId: running.variables!.file.id,
              error: running.error,
            }
          }
        />
      }
      panel={
        <WorkspacePanel
          projectId={projectId}
          jobId={jobId}
          files={data.files}
          onKeep={handleKeep}
          onDeleted={() => setSearchParams({})}
        />
      }
    />
  );
}

interface Props {
  projectId: string;
  chips: Device[];
}

interface FileRun {
  file: ProjectFile;
  settings: RunSettings;
}

/** Gets the chip and the shots of the last time, or those of a chip that is online. */
function getFirstSettings(chips: Device[]): RunSettings {
  const { chip, shots } = useRunPageStore.getState();
  const isThere = chips.some(({ name }) => name === chip);
  const first = chips.find(({ is_online }) => is_online) ?? chips[0];
  return { chip: isThere ? chip : (first?.name ?? ""), shots: shots ?? NaN };
}

async function runFile(
  projectId: string,
  file: ProjectFile,
  view: EditorView,
  settings: RunSettings,
): Promise<string> {
  const isSaved = await saveContent(view).then(
    () => true,
    () => false,
  );
  const run = {
    ...settings,
    name: getCircuitName(file.path),
    qasm: view.state.doc.toString(),
  };
  // what there is no room for is run all the same
  return createJob(run, projectId, isSaved ? file.id : undefined);
}
