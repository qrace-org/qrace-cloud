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

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Download, FilePlus2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { ErrorText } from "@/components/ui/error-text";
import {
  cancelJob,
  deleteJob,
  getJobName,
  getRuns,
  isOpen,
  type Job,
  type Run,
} from "@/lib/api/jobs";

/** The buttons of a job: to keep its circuits as files, to download all that it measured, and to cancel or delete it. That of another is only cancelled. */
export function JobActions({ job, isOwn, onKeep, onDeleted }: Props) {
  const queryClient = useQueryClient();
  const keeping = useMutation({
    mutationFn: async () => onKeep(await getRuns(job)),
  });

  const name = getJobName(job);

  // it may have ended meanwhile, so also if it fails
  const refresh = () => queryClient.invalidateQueries({ queryKey: ["jobs"] });

  async function handleDelete() {
    await deleteJob(job.job_id);
    onDeleted();
    await refresh();
  }

  return (
    <div className="grid gap-3">
      <ErrorText error={keeping.error} />
      <div className="flex flex-wrap justify-end gap-2">
        {job.circuits_url && !job.locked_reason && (
          <Button
            variant="outline"
            onClick={() => keeping.mutate()}
            disabled={keeping.isPending}
          >
            <FilePlus2 className="mr-2 h-4 w-4" />
            Save to files
          </Button>
        )}
        {job.download_url && !job.locked_reason && (
          <Button variant="outline" asChild>
            <a href={job.download_url} download>
              <Download className="mr-2 h-4 w-4" />
              Download
            </a>
          </Button>
        )}
        {/* the keys, or a question that is open would become the other one as the job ends */}
        {isOpen(job) ? (
          <ConfirmDialog
            key="cancel"
            trigger={<Button variant="destructive-outline">Cancel job</Button>}
            title={`Cancel job “${name}”?`}
            description="It cannot be started again."
            confirmText="Cancel job"
            cancelText="Keep"
            isDestructive
            onConfirm={() => cancelJob(job.job_id).finally(refresh)}
          />
        ) : (
          isOwn && (
            <ConfirmDialog
              key="delete"
              trigger={<Button variant="destructive-outline">Delete</Button>}
              title={`Delete job “${name}”?`}
              description="What it measured is lost."
              confirmText="Delete"
              isDestructive
              onConfirm={handleDelete}
            />
          )
        )}
      </div>
    </div>
  );
}

interface Props {
  job: Job;
  /** Whether it is a job of the one who looks at it. */
  isOwn: boolean;
  /** Called with the circuits of the job, to keep them as files. */
  onKeep: (runs: Run[]) => Promise<void>;
  onDeleted: () => void;
}
