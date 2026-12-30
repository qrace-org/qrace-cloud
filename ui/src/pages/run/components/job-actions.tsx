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
import { Download, SquarePen } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { ErrorText } from "@/components/ui/error-text";
import {
  cancelJob,
  deleteJob,
  getRuns,
  isOpen,
  type Job,
} from "@/lib/api/jobs";
import { useDraft } from "../draft";

/** The buttons of a job: to edit its circuit, to download all that it measured, and to cancel or delete it. */
export function JobActions({ job, onDeleted }: Props) {
  const queryClient = useQueryClient();
  const changeDraft = useDraft(({ changeDraft }) => changeDraft);
  const editing = useMutation({
    mutationFn: () => getRuns(job),
    onSuccess: ([run]) => changeDraft(run),
  });

  // it may have ended meanwhile, so also if it fails
  const refresh = () => queryClient.invalidateQueries({ queryKey: ["jobs"] });

  async function handleDelete() {
    await deleteJob(job.job_id);
    onDeleted();
    await refresh();
  }

  return (
    <div className="grid gap-3">
      <ErrorText error={editing.error} />
      <div className="flex flex-wrap justify-end gap-2">
        {job.circuits_url && (
          <Button
            variant="outline"
            onClick={() => editing.mutate()}
            disabled={editing.isPending}
          >
            <SquarePen className="mr-2 h-4 w-4" />
            Edit
          </Button>
        )}
        {job.download_url && (
          <Button variant="outline" asChild>
            <a href={job.download_url} download>
              <Download className="mr-2 h-4 w-4" />
              Download
            </a>
          </Button>
        )}
        {isOpen(job) ? (
          <ConfirmDialog
            trigger={<Button variant="destructive-outline">Cancel job</Button>}
            title="Cancel job?"
            description="It cannot be started again."
            confirmText="Cancel job"
            cancelText="Keep"
            isDestructive
            onConfirm={() => cancelJob(job.job_id).finally(refresh)}
          />
        ) : (
          <ConfirmDialog
            trigger={<Button variant="destructive-outline">Delete</Button>}
            title="Delete job?"
            description="What it measured is lost."
            confirmText="Delete"
            isDestructive
            onConfirm={handleDelete}
          />
        )}
      </div>
    </div>
  );
}

interface Props {
  job: Job;
  onDeleted: () => void;
}
