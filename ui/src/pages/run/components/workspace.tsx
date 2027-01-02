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
import { ChipQuestion } from "@/components/chip-name";
import { Question } from "@/components/ui/confirm-dialog";
import type { Device } from "@/lib/api/devices";
import {
  acceptComputer,
  ChangedComputerError,
  checkComputer,
} from "@/lib/api/encryption";
import {
  getContentQuery,
  getFilesQuery,
  type ProjectFile,
} from "@/lib/api/files";
import type { Project } from "@/lib/api/projects";
import type { Run } from "@/lib/api/jobs";
import { useOpenFiles, useRunPageStore } from "../run-page-state";
import { EditorArea } from "./editor-area";
import { FileList } from "./file-list";
import { History } from "./history";
import { makeFileReader, runFile, saveCircuits } from "./run-file";
import { RUN_SCHEMA, type RunSettings } from "./run-schema";
import { Toolbar } from "./toolbar";
import { WorkspaceLayout } from "./workspace-layout";
import { WorkspacePanel } from "./workspace-panel";

/** The files of a project, those that are open, and the jobs that they were run in. */
export function Workspace({ project, chips }: Props) {
  const { id: projectId, is_encrypted } = project;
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
  const [loadedIds, setLoadedIds] = useState<string[]>([]);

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

  const isLoaded = !!activeFile && loadedIds.includes(activeFile.id);

  const running = useMutation({
    mutationFn: async ({ file, settings }: FileRun) => {
      if (is_encrypted) await checkComputer(projectId, settings.chip);
      return runFile(
        { id: projectId, files: data.files, views: views.current },
        file,
        settings,
      );
    },
    onSettled: () =>
      Promise.all([
        // a job that its chip refused is there too
        queryClient.invalidateQueries({ queryKey: ["jobs"] }),
        queryClient.invalidateQueries({ queryKey: ["files", projectId] }),
      ]),
  });
  const { error } = running;
  const changed = error instanceof ChangedComputerError ? error : undefined;
  const failure =
    error && !changed ? { fileId: running.variables!.file.id, error } : null;
  const run = form.handleSubmit((settings) => {
    if (!activeFile || !isLoaded || running.isPending) return;
    // not in the mutation, which would lead back here from another page
    running.mutate(
      { file: activeFile, settings },
      { onSuccess: (id) => setSearchParams({ job: id }) },
    );
  });

  /** Notes the editor of a file once it has what is in the file, or that it is gone. */
  function handleView(id: string, view: EditorView | null) {
    if (view) views.current.set(id, view);
    else views.current.delete(id);
    setLoadedIds([...views.current.keys()]);
  }

  /** Keeps circuits as new files, and opens the first. */
  async function handleKeep(runs: Run[]) {
    const kept = await saveCircuits(projectId, runs, data.files);
    await queryClient.invalidateQueries({ queryKey: ["files", projectId] });
    openFile(projectId, kept[0].id);
    form.reset({ chip: runs[0].chip, shots: runs[0].shots });
  }

  return (
    <>
      <WorkspaceLayout
        toolbar={
          <Toolbar
            form={form}
            chips={chips}
            onRun={run}
            isRunning={running.isPending}
            isFileOpen={!!activeFile}
            isFileLoaded={isLoaded}
            getCircuit={() => ({
              path: activeFile!.path,
              qasm:
                views.current.get(activeFile!.id)?.state.doc.toString() ?? "",
            })}
          />
        }
        side={
          <div className="flex h-full flex-col">
            <div className="min-h-0 grow">
              <FileList
                project={project}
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
            allFiles={data.files}
            activeFile={activeFile}
            isStorageFull={
              !!activeFile &&
              data.used_bytes + activeFile.bytes > data.max_bytes
            }
            chip={chips.find(({ name }) => name === form.watch("chip"))}
            getView={(id) => views.current.get(id)}
            readFile={makeFileReader(
              { files: data.files, views: views.current },
              ({ id: fileId }) =>
                queryClient.fetchQuery(getContentQuery({ projectId, fileId })),
            )}
            onView={handleView}
            onRun={run}
            onSave={() => setIsSavingVersion(true)}
            failure={failure}
          />
        }
        panel={
          <WorkspacePanel
            projectId={projectId}
            chip={form.watch("chip")}
            jobId={jobId}
            files={data.files}
            onKeep={handleKeep}
            onDeleted={() => setSearchParams({})}
          />
        }
      />
      {changed && (
        <Question
          isOpen
          onOpenChange={running.reset}
          title={
            <ChipQuestion
              name={changed.chip}
              text={`Accept another computer for “${changed.chip}”?`}
            />
          }
          description={`Whoever runs it can read the jobs that you send, so ask them whether its fingerprint is ${splitFingerprint(changed.fingerprint)}.`}
          confirmText="Accept"
          onConfirm={() => acceptComputer(projectId, changed)}
        />
      )}
    </>
  );
}

interface Props {
  project: Project;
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

/** Puts a fingerprint in groups, which are compared more easily and fit any screen. */
function splitFingerprint(fingerprint: string): string {
  return fingerprint.replace(/(.{8})(?=.)/g, "$1 ");
}
