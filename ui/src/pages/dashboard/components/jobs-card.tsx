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
import { DashboardCard } from "./dashboard-card";

const MAX_SHOWN = 5;

/** Lists one's last jobs for a project. */
export function JobsCard({ projectId }: Props) {
  const { data: jobs } = useSuspenseInfiniteQuery(getJobsQuery(projectId));

  return (
    <DashboardCard title="Jobs" to="/run">
      <DataTable
        columns={JOB_COLUMNS}
        data={jobs.slice(0, MAX_SHOWN)}
        emptyText="No jobs"
        options={{ getRowId: ({ job_id }) => job_id }}
      />
    </DashboardCard>
  );
}

interface Props {
  projectId: string;
}
