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
import { requestsQuery } from "@/lib/api/requests";
import { makeRequestAddress } from "@/lib/wishes";
import { COLUMNS } from "./components/columns";
import { NewRequestPanel } from "./components/new-request-panel";
import { RequestSummary } from "./components/request-summary";

/** Lists what one asked for and what became of it, and asks for more. */
export function RequestsPage() {
  const { data: requests } = useSuspenseQuery(requestsQuery);

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader
        title="My requests"
        description="Ask for chip time, a project, a place in one, or to send your own pulses."
      >
        <Button asChild>
          <Link to={makeRequestAddress("time")}>
            <Plus className="mr-2 h-4 w-4" />
            New request
          </Link>
        </Button>
      </PageHeader>
      <DataTable
        columns={COLUMNS}
        data={requests}
        searchLabel="Search requests"
        emptyText="You have asked for nothing yet."
        getDrawerContent={({ original }) => <RequestSummary request={original} />}
      />
      <NewRequestPanel />
    </main>
  );
}
