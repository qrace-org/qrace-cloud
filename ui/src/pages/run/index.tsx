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

import { zodResolver } from "@hookform/resolvers/zod";
import {
  useMutation,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { useEffect } from "react";
import { useForm } from "react-hook-form";
import { useSearchParams } from "react-router-dom";
import { PageHeader } from "@/components/ui/page-header";
import { useCurrentProject } from "@/hooks/use-current-project";
import { devicesQuery } from "@/lib/api/devices";
import { createJob, type Run } from "@/lib/api/jobs";
import { CircuitCard } from "./components/circuit-card";
import { JobsTable } from "./components/jobs-table";
import { ResultsCard } from "./components/results-card";
import { RUN_SCHEMA } from "./components/run-schema";
import { getDraft, saveDraft } from "./draft";

/** Runs a circuit on a chip, and shows one's jobs and what they measured. The address says which job is open. */
export function RunPage() {
  const queryClient = useQueryClient();
  const { data: chips } = useSuspenseQuery(devicesQuery);
  const { project } = useCurrentProject();
  const [searchParams, setSearchParams] = useSearchParams();
  const jobId = searchParams.get("job");
  const firstChip = chips.find(({ is_online }) => is_online) ?? chips[0];
  const form = useForm({
    resolver: zodResolver(RUN_SCHEMA),
    defaultValues: {
      ...getDraft(),
      chip: getDraft().chip || (firstChip?.name ?? ""),
    },
  });
  useEffect(() => () => saveDraft(form.getValues()), [form]);

  const { mutate, reset, isPending, error } = useMutation({
    mutationFn: (run: Run) => createJob(run, project!.id),
    // a job that its chip refused is there too
    onSettled: () => queryClient.invalidateQueries({ queryKey: ["jobs"] }),
  });

  function handleRun(run: Run) {
    // not in the mutation, which would lead back here from another page
    mutate(run, { onSuccess: (id) => setSearchParams({ job: id }) });
  }

  function handleEdit(run: Run) {
    form.reset(run);
    if (!isPending) reset();
  }

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Run" />
      <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-2">
        <CircuitCard
          form={form}
          chips={chips}
          isProjectChosen={!!project}
          onRun={handleRun}
          isRunning={isPending}
          error={error}
        />
        <ResultsCard
          jobId={jobId}
          onEdit={handleEdit}
          onDeleted={() => setSearchParams({})}
        />
      </div>
      {project && <JobsTable key={project.id} projectId={project.id} />}
    </main>
  );
}
