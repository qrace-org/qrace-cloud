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

import { useSuspenseInfiniteQuery } from "@tanstack/react-query";
import { JOB_COLUMNS } from "@/components/job-columns";
import { DataTable } from "@/components/ui/data-table";
import { getJobsQuery } from "@/lib/api/jobs";
import { getLoadMore } from "@/lib/api/whole-list";

/** Lists one's jobs for a project, the newest first. */
export function JobsTable({ projectId }: Props) {
  const jobs = useSuspenseInfiniteQuery(getJobsQuery(projectId));

  return (
    <section className="grid grid-cols-1 gap-3">
      <h2 className="text-xl font-semibold tracking-tight">Jobs</h2>
      <DataTable
        columns={JOB_COLUMNS}
        data={jobs.data}
        searchLabel="Search jobs"
        emptyText="No jobs"
        loadMore={getLoadMore(jobs)}
        options={{ getRowId: ({ job_id }) => job_id }}
      />
    </section>
  );
}

interface Props {
  projectId: string;
}
