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
import { projectsQuery } from "@/lib/api/projects";
import { tokensQuery } from "@/lib/api/tokens";
import { COLUMNS } from "./components/columns";
import { NewTokenPanel } from "./components/new-token-panel";
import { TokenSummary } from "./components/token-summary";

/** Lists one's tokens, and makes and deletes them. */
export function TokensPage() {
  const { data: tokens } = useSuspenseQuery(tokensQuery);
  const { data: projects } = useSuspenseQuery(projectsQuery);
  const rows = tokens.map((token) => ({
    ...token,
    project:
      projects.find(({ id }) => id === token.project_id)?.name ?? "No project",
  }));

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader
        title="Tokens"
        description="A program shows a token to use the chips in your name."
      >
        <NewTokenPanel />
      </PageHeader>
      <DataTable
        columns={COLUMNS}
        data={rows}
        searchLabel="Search tokens"
        emptyText="You have no tokens yet."
        getDrawerContent={({ original }) => <TokenSummary token={original} />}
      />
    </main>
  );
}
