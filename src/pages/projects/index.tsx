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


import { useSuspenseQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { DataTable } from "@/components/ui/data-table";
import { PageHeader } from "@/components/ui/page-header";
import { meQuery } from "@/lib/api/auth";
import { projectsQuery } from "@/lib/api/projects";
import { makeRequestAddress } from "@/lib/wishes";
import { COLUMNS } from "./components/columns";
import { ProjectSummary } from "./components/project-summary";

/** Lists the projects that one is in, with their time and their members. */
export function ProjectsPage() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: projects } = useSuspenseQuery(projectsQuery);
  const rows = projects.map((project) => ({
    ...project,
    role: project.owner_id === me.id ? "Owner" : "Member",
  }));

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader
        title="Projects"
        description="A project has time on the chips, which the jobs of its members use."
      >
        <div className="flex flex-wrap gap-3">
          <Button variant="outline" asChild>
            <Link to={makeRequestAddress("membership")}>Join a project</Link>
          </Button>
          <Button asChild>
            <Link to={makeRequestAddress("new-project")}>
              <Plus className="mr-2 h-4 w-4" />
              New project
            </Link>
          </Button>
        </div>
      </PageHeader>
      <DataTable
        columns={COLUMNS}
        data={rows}
        searchLabel="Search projects"
        emptyText="You are in no project yet."
        getDrawerContent={({ original }) => (
          <ProjectSummary project={original} myId={me.id} />
        )}
      />
    </main>
  );
}
