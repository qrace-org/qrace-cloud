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
import {
  decidedRequestsQuery,
  type Request,
  waitingRequestsQuery,
} from "@/lib/api/requests";
import { DECIDED_COLUMNS, WAITING_COLUMNS } from "./components/columns";
import { Approval } from "./components/approval";

/** Lists what others ask for and one decides on, and what was decided before. */
export function ApprovalsPage() {
  const { data: waiting } = useSuspenseQuery(waitingRequestsQuery);
  const [opened, setOpened] = useState<Request>();
  const [isOpen, setIsOpen] = useState(false);

  function handleOpen(request: Request) {
    setOpened(request);
    setIsOpen(true);
  }

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader
        title="To decide"
        description="What others ask for, and you can grant or decline."
      />
      <Tabs defaultValue="waiting">
        <TabsList className="mb-4">
          <TabsTrigger value="waiting">Waiting</TabsTrigger>
          <TabsTrigger value="decided">Decided</TabsTrigger>
        </TabsList>
        <TabsContent value="waiting">
          <DataTable
            columns={WAITING_COLUMNS}
            data={waiting}
            searchLabel="Search requests"
            emptyText="Nothing waits for you."
            onRowClick={({ original }) => handleOpen(original)}
          />
        </TabsContent>
        <TabsContent value="decided">
          <Suspense>
            <DecidedRequests onOpen={handleOpen} />
          </Suspense>
        </TabsContent>
      </Tabs>
      <Panel isOpen={isOpen} onOpenChange={setIsOpen}>
        {opened && (
          <Approval
            key={opened.id}
            request={opened}
            next={waiting.find(({ id }) => id !== opened.id)}
            onNext={handleOpen}
          />
        )}
      </Panel>
    </main>
  );
}

function DecidedRequests({ onOpen }: { onOpen: (request: Request) => void }) {
  const { data: decided } = useSuspenseQuery(decidedRequestsQuery);

  return (
    <DataTable
      columns={DECIDED_COLUMNS}
      data={decided}
      searchLabel="Search requests"
      emptyText="Nothing was decided yet."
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
