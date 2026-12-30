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
import { announcementsQuery } from "@/lib/api/notices";
import { AnnouncementSummary } from "./components/announcement-summary";
import { COLUMNS } from "./components/columns";
import { NewAnnouncementPanel } from "./components/new-announcement-panel";

/** Lists what was announced to anyone, also what is for later or over. Administrators announce more here. */
export function AdminAnnouncementsPage() {
  const { data: announcements } = useSuspenseQuery(announcementsQuery);
  const emails = useEmails();
  const rows = announcements.map((announcement) => ({
    ...announcement,
    audience: announcement.user_id
      ? (emails.get(announcement.user_id) ?? "")
      : "Everyone",
  }));

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Announcements">
        <NewAnnouncementPanel />
      </PageHeader>
      <DataTable
        columns={COLUMNS}
        data={rows}
        searchLabel="Search announcements"
        emptyText="No announcements"
        getDrawerContent={({ original }) => (
          <AnnouncementSummary announcement={original} />
        )}
      />
    </main>
  );
}
