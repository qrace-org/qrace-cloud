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

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import type { Job } from "@/lib/api/jobs";
import { type Project, projectsQuery } from "@/lib/api/projects";
import { JobLock } from "../job-lock";
import { ProjectName } from "../project-name";

const PROJECT = {
  id: "7",
  name: "Optics",
  is_encrypted: true,
  has_clear_copies: false,
} as Project;
const JOB = { job_id: "1", project_id: "7", is_encrypted: true } as Job;

it.each([
  ["that is encrypted", {}, 1],
  ["that is not encrypted", { is_encrypted: false }, 0],
  ["of which something is still in the clear", { has_clear_copies: true }, 0],
])("locks a project %s", (_, change, count) => {
  render(<ProjectName project={{ ...PROJECT, ...change }} />);

  expect(screen.getByText("Optics")).toBeVisible();
  expect(screen.queryAllByRole("img", { name: "Encrypted" })).toHaveLength(
    count,
  );
});

it.each([
  ["that is encrypted", {}, {}, 1],
  ["that is not encrypted", { is_encrypted: false }, {}, 0],
  ["that a chip may have in the clear", {}, { has_clear_copies: true }, 0],
  ["of a project that one has left", { project_id: "8" }, {}, 1],
])("locks a job %s", async (_, jobChange, projectChange, count) => {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { staleTime: Infinity } },
  });
  queryClient.setQueryData(projectsQuery.queryKey, [
    { ...PROJECT, ...projectChange },
  ]);
  render(
    <QueryClientProvider client={queryClient}>
      <JobLock job={{ ...JOB, ...jobChange }} />
    </QueryClientProvider>,
  );

  expect(screen.queryAllByRole("img", { name: "Encrypted" })).toHaveLength(
    count,
  );
});
