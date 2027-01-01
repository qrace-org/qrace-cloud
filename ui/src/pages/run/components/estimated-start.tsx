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

import { useQuery } from "@tanstack/react-query";
import { DetailItem } from "@/components/ui/detail-item";
import { RelativeTime } from "@/components/ui/relative-time";
import { getEstimateQuery, type Job } from "@/lib/api/jobs";

/** Says when a job that waits is likely to start, as far as its chip knows. */
export function EstimatedStart({ job }: Props) {
  const { data } = useQuery(getEstimateQuery(job));
  if (job.status !== "pending" || !data?.starts_at) return null;

  return (
    <DetailItem label="Estimated start">
      <RelativeTime time={data.starts_at} />
    </DetailItem>
  );
}

interface Props {
  job: Job;
}
