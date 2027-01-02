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

import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { ChipName } from "@/components/chip-name";
import { JobLock } from "@/components/job-lock";
import { DetailItem } from "@/components/ui/detail-item";
import { ErrorText } from "@/components/ui/error-text";
import { RelativeTime } from "@/components/ui/relative-time";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { StatusBadge } from "@/components/ui/status-badge";
import { meQuery } from "@/lib/api/auth";
import type { ProjectFile } from "@/lib/api/files";
import {
  getJobName,
  getJobQuery,
  type Job,
  type JobResult,
  type Run,
} from "@/lib/api/jobs";
import { formatSeconds } from "@/lib/time";
import { cn } from "@/lib/utils";
import { useRunPageStore } from "../run-page-state";
import { CountsView } from "./counts-view";
import { EstimatedStart } from "./estimated-start";
import { JobActions } from "./job-actions";
import { OtherUserDetails } from "./other-user-details";
import { RawView } from "./raw-view";

/** Shows a job: how far it is, what it measured or why it failed, and what one can do with it. */
export function ResultsView({ jobId, files, onKeep, onDeleted }: Props) {
  const { openFile, isPanelRight } = useRunPageStore();
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: job, error } = useQuery({
    ...getJobQuery(jobId ?? ""),
    enabled: !!jobId,
  });
  if (!jobId) {
    return <p className="text-sm text-muted-foreground">No job selected</p>;
  }
  if (!job) return <ErrorText error={error} />;
  const file = files.find(({ id }) => id === job.source?.file_id);
  const isOwn = job.user_id === me.id;

  return (
    <div className="grid grid-cols-1 gap-6 text-sm">
      <ErrorText error={error} />
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex items-center gap-3">
          <h2 className="font-medium [overflow-wrap:anywhere]">
            {getJobName(job)}
            <JobLock job={job} />
          </h2>
          <StatusBadge status={job.status} />
        </div>
        <JobActions
          key={job.job_id}
          job={job}
          isOwn={isOwn}
          onKeep={onKeep}
          onDeleted={onDeleted}
        />
      </div>
      <div
        className={cn(
          "grid grid-cols-1 items-start gap-6",
          !isPanelRight && "lg:grid-cols-2",
        )}
      >
        <dl className="grid gap-3">
          {!isOwn && <OtherUserDetails job={job} />}
          {file && job.project_id && (
            <DetailItem label="File">
              <button
                type="button"
                className="font-medium underline-offset-4 hover:underline"
                onClick={() => openFile(job.project_id!, file.id)}
              >
                {file.path}
              </button>
            </DetailItem>
          )}
          <DetailItem label="Chip">
            <ChipName name={job.device} twinOf={job.twin_of ?? null} />
          </DetailItem>
          {job.shots && <DetailItem label="Shots">{job.shots}</DetailItem>}
          {job.qpu_seconds != null && (
            <DetailItem label="Time">
              {formatSeconds(job.qpu_seconds)}
            </DetailItem>
          )}
          <DetailItem label="Created">
            <RelativeTime time={job.created_at} />
          </DetailItem>
          <EstimatedStart job={job} />
          {job.is_waiting_for_key && (
            <DetailItem
              label="Waiting for"
              info="The chip has restarted. It can run the job once a member has unlocked the project"
            >
              Member
            </DetailItem>
          )}
          {job.cancellation_reason && (
            <DetailItem label="Reason">{job.cancellation_reason}</DetailItem>
          )}
        </dl>
        {job.locked_reason && (
          <p className="text-muted-foreground first-letter:uppercase">
            {job.locked_reason}
          </p>
        )}
        {job.failure_reason && (
          <p
            role="alert"
            className="text-destructive [overflow-wrap:anywhere] first-letter:uppercase"
          >
            {job.failure_reason}
          </p>
        )}
        {job.result && (
          <OutcomeTabs key={job.job_id} job={job} result={job.result} />
        )}
      </div>
    </div>
  );
}

interface Props {
  /** Null if none is open. */
  jobId: string | null;
  files: ProjectFile[];
  onKeep: (runs: Run[]) => Promise<void>;
  onDeleted: () => void;
}

/** Shows the counts of a job and what they were told from, or that alone if no outcomes were asked for. */
function OutcomeTabs({ job, result }: OutcomeTabsProps) {
  if (!job.download_url) return <CountsView result={result} />;
  if ((result.meas_level ?? 2) < 2) {
    return <RawView jobId={job.job_id} result={result} />;
  }

  return (
    <Tabs defaultValue="counts">
      <TabsList>
        <TabsTrigger value="counts">Counts</TabsTrigger>
        <TabsTrigger value="raw">Raw</TabsTrigger>
      </TabsList>
      <TabsContent value="counts">
        <CountsView result={result} />
      </TabsContent>
      <TabsContent value="raw">
        <RawView jobId={job.job_id} result={result} />
      </TabsContent>
    </Tabs>
  );
}

interface OutcomeTabsProps {
  job: Job;
  result: JobResult;
}
