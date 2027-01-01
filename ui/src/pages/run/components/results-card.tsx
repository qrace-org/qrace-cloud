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

import { useQuery } from "@tanstack/react-query";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { DetailItem } from "@/components/ui/detail-item";
import { ErrorText } from "@/components/ui/error-text";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { getJobName, getJobQuery, type Run } from "@/lib/api/jobs";
import { formatSeconds } from "@/lib/time";
import { CountsView } from "./counts-view";
import { EstimatedStart } from "./estimated-start";
import { JobActions } from "./job-actions";

/** Shows a job: how far it is, what it measured or why it failed, and what one can do with it. */
export function ResultsCard({ jobId, onEdit, onDeleted }: Props) {
  const { data: job, error } = useQuery({
    ...getJobQuery(jobId ?? ""),
    enabled: !!jobId,
  });

  return (
    <Card>
      <CardHeader className="flex-row items-center justify-between space-y-0">
        <CardTitle>Results</CardTitle>
        {job && <StatusBadge status={job.status} />}
      </CardHeader>
      <CardContent className="grid grid-cols-1 gap-6 text-sm">
        {!jobId && <p className="text-muted-foreground">No job selected</p>}
        <ErrorText error={error} />
        {job && (
          <>
            <dl className="grid gap-3">
              <DetailItem label="Name">
                <span className="[overflow-wrap:anywhere]">
                  {getJobName(job)}
                </span>
              </DetailItem>
              <DetailItem label="Chip">{job.device}</DetailItem>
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
              {job.cancellation_reason && (
                <DetailItem label="Reason">
                  {job.cancellation_reason}
                </DetailItem>
              )}
            </dl>
            {job.failure_reason && (
              <p
                role="alert"
                className="text-destructive [overflow-wrap:anywhere] first-letter:uppercase"
              >
                {job.failure_reason}
              </p>
            )}
            {job.result && <CountsView key={job.job_id} result={job.result} />}
            <JobActions
              key={`${job.job_id} actions`}
              job={job}
              onEdit={onEdit}
              onDeleted={onDeleted}
            />
          </>
        )}
      </CardContent>
    </Card>
  );
}

interface Props {
  /** Null if none is open. */
  jobId: string | null;
  onEdit: (run: Run) => void;
  onDeleted: () => void;
}
