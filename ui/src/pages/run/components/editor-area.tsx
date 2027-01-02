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

import type { Text } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { type ReactNode, useState } from "react";
import { Group, Panel, useDefaultLayout } from "react-resizable-panels";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { useIsPhone } from "@/hooks/use-is-phone";
import type { Device } from "@/lib/api/devices";
import type { ProjectFile } from "@/lib/api/files";
import { BELL_CIRCUIT } from "@/lib/qasm/language";
import { dismissUnsaved, type SaveState } from "@/lib/shared-file/content";
import { cn } from "@/lib/utils";
import { useRunPageStore } from "../run-page-state";
import { findTutorial } from "../tutorials";
import { CircuitView } from "./circuit-view";
import { FileEditor } from "./file-editor";
import { FileTabs } from "./file-tabs";
import { ResizeHandle } from "./resize-handle";
import { SplitPane } from "./split-pane";
import { StorageWarning } from "./storage-warning";
import { TutorialsButton } from "./tutorials-button";
import { TutorialsView } from "./tutorials-view";
import { useNewFile } from "./use-new-file";

/** The open files as tabs, with the editor of the one in front. The others keep theirs, with what can be undone in it. Beside
 * it is the circuit or a tutorial, if one wants it. */
export function EditorArea({
  projectId,
  files,
  allFiles,
  activeFile,
  isStorageFull,
  chip,
  getView,
  readFile,
  onView,
  onRun,
  onSave,
  failure,
}: Props) {
  const [states, setStates] = useState<Record<string, SaveState>>({});
  const [texts, setTexts] = useState<Record<string, Text>>({});
  const splitView = useRunPageStore(({ splitView }) => splitView);
  const unsaved = files.filter(({ id }) => states[id]?.isSaved === false);

  const { tutorialId, setTutorialId } = useRunPageStore();
  const isTutorialOpen = findTutorial(tutorialId) !== undefined;
  const failed = failure?.fileId === activeFile?.id ? failure?.error : null;
  const text = activeFile && texts[activeFile.id];

  const editors = activeFile ? (
    <div className="flex h-full flex-col">
      <div className="flex shrink-0 border-b bg-muted/40">
        <FileTabs
          projectId={projectId}
          files={files}
          activeId={activeFile.id}
          unsavedIds={unsaved.map(({ id }) => id)}
          failedIds={unsaved
            .filter(({ id }) => states[id].error)
            .map(({ id }) => id)}
          onDiscard={(id) => dismissUnsaved(getView(id)!)}
        />
        <TutorialsButton />
      </div>
      {isStorageFull && <StorageWarning projectId={projectId} />}
      {files.map(({ id, path }) => (
        <div
          key={id}
          id={`file-${id}`}
          role="tabpanel"
          aria-label={path}
          className={cn("min-h-0 grow", id !== activeFile.id && "hidden")}
        >
          <FileEditor
            address={{ projectId, fileId: id }}
            path={path}
            isShown={id === activeFile.id}
            chip={chip}
            onView={(view) => {
              onView(id, view);
              if (!view) setTexts(({ [id]: _closed, ...texts }) => texts);
            }}
            onText={(text) => setTexts((texts) => ({ ...texts, [id]: text }))}
            onState={(state) =>
              setStates((states) => ({ ...states, [id]: state }))
            }
            onRun={onRun}
            onSave={onSave}
            failure={failure?.fileId === id ? failure.error : null}
          />
        </div>
      ))}
      <div className="grid gap-1 px-3 empty:hidden [&>*]:py-2">
        <ErrorText error={states[activeFile.id]?.error ?? null} />
        <ErrorText error={failed ?? null} />
      </div>
    </div>
  ) : (
    <NoFile projectId={projectId} />
  );

  const isCircuitShown = splitView === "circuit" && activeFile;
  return (
    <Split
      beside={
        isCircuitShown ? (
          <SplitPane title="Circuit" openerId="show-circuit">
            {text && (
              <CircuitView
                key={activeFile.id}
                file={activeFile}
                doc={text}
                allFiles={allFiles}
                readFile={readFile}
              />
            )}
          </SplitPane>
        ) : (
          splitView === "tutorials" && (
            <SplitPane
              title="Tutorials"
              openerId="show-tutorials"
              onBack={isTutorialOpen ? () => setTutorialId(null) : undefined}
            >
              <TutorialsView projectId={projectId} />
            </SplitPane>
          )
        )
      }
    >
      {editors}
    </Split>
  );
}

interface Props {
  projectId: string;
  /** Those that are open. */
  files: ProjectFile[];
  /** All of the project, which these may include. */
  allFiles: ProjectFile[];
  /** The one in front. Without it, none is open. */
  activeFile?: ProjectFile;
  /** Whether there is no room for another version of it. */
  isStorageFull: boolean;
  /** The chip that is chosen, whose qubits and frames the editor offers. */
  chip?: Device;
  /** Gives the editor of a file that is open. */
  getView: (fileId: string) => EditorView | undefined;
  /** Reads any file of the project by its path, if it is there. */
  readFile: (path: string) => Promise<string | undefined>;
  /** Gets the editor of each file, and null once it is closed. */
  onView: (fileId: string, view: EditorView | null) => void;
  onRun: () => void;
  /** Called when one wants a version of the file in front. */
  onSave: () => void;
  /** Why a file did not run, if the last one did not. */
  failure: { fileId: string; error: Error } | null;
}

/** The editor, and something on its right, or below it on a phone. */
function Split({ beside, children }: SplitProps) {
  const isPhone = useIsPhone();
  const layout = useDefaultLayout({
    id: "run-split",
    panelIds: beside ? ["code", "beside"] : ["code"],
  });

  return (
    <Group {...layout} orientation={isPhone ? "vertical" : "horizontal"}>
      <Panel id="code" minSize="20%">
        {children}
      </Panel>
      {beside && (
        <>
          <ResizeHandle label="Resize editor" />
          <Panel id="beside" defaultSize="50%" minSize="20%">
            {beside}
          </Panel>
        </>
      )}
    </Group>
  );
}

interface SplitProps {
  /** Nothing if the editor has all the place. */
  beside: ReactNode;
  children: ReactNode;
}

/** What is there while no file is open: for a project that has none, a circuit to begin with. */
function NoFile({ projectId }: { projectId: string }) {
  const creation = useNewFile(projectId);

  return (
    <div className="grid h-full place-content-center justify-items-center gap-4 p-6 text-sm text-muted-foreground">
      <p>No file open</p>
      <Button
        variant="outline"
        onClick={() => creation.mutate({ path: "bell", qasm: BELL_CIRCUIT })}
        disabled={creation.isPending}
      >
        Example
      </Button>
      <TutorialsButton />
      <ErrorText error={creation.error} />
    </div>
  );
}
