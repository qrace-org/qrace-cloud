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

import { useSuspenseQuery } from "@tanstack/react-query";
import { Maximize2, Minimize2, PanelBottom, PanelRight, X } from "lucide-react";
import { IconButton } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useIsPhone } from "@/hooks/use-is-phone";
import { meQuery } from "@/lib/api/auth";
import type { ProjectFile } from "@/lib/api/files";
import type { Run } from "@/lib/api/jobs";
import { type PanelTab, useRunPageStore } from "../run-page-state";
import { CalibrationTab } from "./calibration-tab";
import { JobsTable } from "./jobs-table";
import { ResultsView } from "./results-view";

/**
 * What the circuits measured, the jobs that they were run in, and the calibration of the chip for an administrator: below the
 * editor or on its right.
 */
export function WorkspacePanel({
  projectId,
  chip,
  jobId,
  files,
  onKeep,
  onDeleted,
}: Props) {
  const isPhone = useIsPhone();
  const { data: me } = useSuspenseQuery(meQuery);
  const {
    panelTab,
    showInPanel,
    isPanelRight,
    movePanel,
    isPanelFull,
    setIsPanelFull,
    togglePanel,
  } = useRunPageStore();

  return (
    <Tabs
      // one may have been an administrator when one left
      value={me.is_admin || panelTab !== "calibration" ? panelTab : "results"}
      onValueChange={(tab) => showInPanel(tab as PanelTab)}
      className="flex h-full flex-col"
    >
      <div className="flex shrink-0 items-center gap-1 border-b px-2 py-1">
        <TabsList className="mr-auto h-8 bg-transparent p-0">
          <TabsTrigger value="results">Results</TabsTrigger>
          <TabsTrigger value="jobs">Jobs</TabsTrigger>
          {me.is_admin && (
            <TabsTrigger value="calibration">Calibration</TabsTrigger>
          )}
        </TabsList>
        {!isPhone && (
          <>
            <IconButton
              variant="ghost"
              className="h-7 w-7"
              Icon={isPanelRight ? PanelBottom : PanelRight}
              tooltip={isPanelRight ? "Move down" : "Move right"}
              aria-label={isPanelRight ? "Move panel down" : "Move panel right"}
              onClick={movePanel}
            />
            <IconButton
              variant="ghost"
              className="h-7 w-7"
              Icon={isPanelFull ? Minimize2 : Maximize2}
              tooltip={isPanelFull ? "Restore" : "Maximize"}
              aria-label={isPanelFull ? "Restore panel" : "Maximize panel"}
              onClick={() => setIsPanelFull(!isPanelFull)}
            />
          </>
        )}
        <IconButton
          variant="ghost"
          className="h-7 w-7"
          Icon={X}
          tooltip="Close"
          aria-label="Close panel"
          onClick={togglePanel}
        />
      </div>
      <TabsContent
        value="results"
        className="mt-0 min-h-0 grow overflow-y-auto p-4"
      >
        <ResultsView
          jobId={jobId}
          files={files}
          onKeep={onKeep}
          onDeleted={onDeleted}
        />
      </TabsContent>
      <TabsContent
        value="jobs"
        className="mt-0 min-h-0 grow overflow-y-auto p-4"
      >
        <JobsTable projectId={projectId} />
      </TabsContent>
      {me.is_admin && chip && (
        <TabsContent
          value="calibration"
          className="mt-0 min-h-0 grow overflow-y-auto p-4"
        >
          <CalibrationTab chip={chip} />
        </TabsContent>
      )}
    </Tabs>
  );
}

interface Props {
  projectId: string;
  /** The name of the chosen chip. Empty if there is none. */
  chip: string;
  /** The job whose results are shown. Null if none is open. */
  jobId: string | null;
  files: ProjectFile[];
  /** Called with the circuits of a job, to keep them as files. */
  onKeep: (runs: Run[]) => Promise<void>;
  onDeleted: () => void;
}
