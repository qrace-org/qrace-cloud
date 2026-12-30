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
import { devicesQuery } from "@/lib/api/devices";
import { COLUMNS } from "./components/columns";

/** Lists the chips for administrators, each with a page to look after it. */
export function AdminChipsPage() {
  const { data: devices } = useSuspenseQuery(devicesQuery);

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Chips" />
      <DataTable
        columns={COLUMNS}
        data={devices}
        searchLabel="Search chips"
        emptyText="No chips"
      />
    </main>
  );
}
