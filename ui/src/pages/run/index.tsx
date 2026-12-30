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
import { useSearchParams } from "react-router-dom";
import { PageHeader } from "@/components/ui/page-header";
import { useCurrentProject } from "@/hooks/use-current-project";
import { createJob, type Run } from "@/lib/api/jobs";
import { CircuitCard } from "./components/circuit-card";
import { JobsTable } from "./components/jobs-table";
import { ResultsCard } from "./components/results-card";

/** Runs a circuit on a chip, and shows one's jobs and what they measured. The address says which job is open. */
export function RunPage() {
  const queryClient = useQueryClient();
  const { project } = useCurrentProject();
  const [searchParams, setSearchParams] = useSearchParams();
  const jobId = searchParams.get("job");

  const { mutate, reset, isPending, error } = useMutation({
    mutationFn: (run: Run) => createJob(run, project!.id),
    onSuccess: (id) => setSearchParams({ job: id }),
    // a job that its chip refused is there too
    onSettled: () => queryClient.invalidateQueries({ queryKey: ["jobs"] }),
  });

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Run" />
      <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-2">
        <CircuitCard
          onRun={mutate}
          onChange={reset}
          isRunning={isPending}
          error={error}
        />
        <ResultsCard jobId={jobId} onDeleted={() => setSearchParams({})} />
      </div>
      {project && <JobsTable projectId={project.id} />}
    </main>
  );
}
