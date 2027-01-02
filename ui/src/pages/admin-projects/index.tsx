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
import { DataTable } from "@/components/ui/data-table";
import { PageHeader } from "@/components/ui/page-header";
import { useEmails } from "@/hooks/use-emails";
import { meQuery } from "@/lib/api/auth";
import { allProjectsQuery, type Project } from "@/lib/api/projects";
import { COLUMNS } from "./components/columns";
import { NewProjectPanel } from "./components/new-project-panel";
import { ProjectSummary } from "./components/project-summary";

/** Lists the projects of everyone for administrators, who make, change and delete them. */
export function AdminProjectsPage() {
  const { data: projects } = useSuspenseQuery(allProjectsQuery);
  const emails = useEmails();
  const { data: me } = useSuspenseQuery(meQuery);
  const rows = projects.map((project) => ({
    ...project,
    name: isMine(project, me.id) ? "Personal" : project.name,
    owner: emails.get(project.owner_id) ?? "",
  }));

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Projects">
        <NewProjectPanel />
      </PageHeader>
      <DataTable
        columns={COLUMNS}
        data={rows}
        searchLabel="Search projects"
        emptyText="No projects"
        getDrawerContent={({ original }) => (
          <ProjectSummary project={original} myId={me.id} />
        )}
      />
    </main>
  );
}

/** Whether a project is the one that only this user has. */
function isMine({ is_personal, owner_id }: Project, userId: string): boolean {
  return is_personal && owner_id === userId;
}
