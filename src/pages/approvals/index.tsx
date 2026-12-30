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
import { type ReactNode, Suspense, useState } from "react";
import { DataTable } from "@/components/ui/data-table";
import { PageHeader } from "@/components/ui/page-header";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useNamedRequests } from "@/hooks/use-named-requests";
import {
  pendingRequestsQuery,
  type Request,
  resolvedRequestsQuery,
} from "@/lib/api/requests";
import { PENDING_COLUMNS, RESOLVED_COLUMNS } from "./components/columns";
import { Approval } from "./components/approval";

/** Lists what others ask for and one decides on, and what was decided before. */
export function ApprovalsPage() {
  const { data } = useSuspenseQuery(pendingRequestsQuery);
  const pending = useNamedRequests(data);
  const [opened, setOpened] = useState<Request>();
  const [isOpen, setIsOpen] = useState(false);

  function handleOpen(request: Request) {
    setOpened(request);
    setIsOpen(true);
  }

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Approvals" />
      <Tabs defaultValue="pending">
        <TabsList className="mb-4">
          <TabsTrigger value="pending">Pending</TabsTrigger>
          <TabsTrigger value="resolved">Resolved</TabsTrigger>
        </TabsList>
        <TabsContent value="pending">
          <DataTable
            columns={PENDING_COLUMNS}
            data={pending}
            searchLabel="Search requests"
            emptyText="No requests"
            onRowClick={({ original }) => handleOpen(original)}
          />
        </TabsContent>
        <TabsContent value="resolved">
          <Suspense>
            <ResolvedRequests onOpen={handleOpen} />
          </Suspense>
        </TabsContent>
      </Tabs>
      <Panel isOpen={isOpen} onOpenChange={setIsOpen}>
        {opened && (
          <Approval
            key={opened.id}
            request={opened}
            next={pending.find(({ id }) => id !== opened.id)}
            onNext={handleOpen}
          />
        )}
      </Panel>
    </main>
  );
}

function ResolvedRequests({ onOpen }: { onOpen: (request: Request) => void }) {
  const { data } = useSuspenseQuery(resolvedRequestsQuery);
  const resolved = useNamedRequests(data);

  return (
    <DataTable
      columns={RESOLVED_COLUMNS}
      data={resolved}
      searchLabel="Search requests"
      emptyText="No requests"
      onRowClick={({ original }) => onOpen(original)}
    />
  );
}

/** The panel at the side. It is not that of the list, as a request that is decided leaves the list and is to stay in sight. */
function Panel({ isOpen, onOpenChange, children }: PanelProps) {
  return (
    <Sheet open={isOpen} onOpenChange={onOpenChange}>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-md"
      >
        {children}
      </SheetContent>
    </Sheet>
  );
}

interface PanelProps {
  isOpen: boolean;
  onOpenChange: (isOpen: boolean) => void;
  children: ReactNode;
}
