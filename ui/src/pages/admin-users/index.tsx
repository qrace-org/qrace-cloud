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
import { usersQuery } from "@/lib/api/users";
import { COLUMNS } from "./components/columns";
import { UserSummary } from "./components/user-summary";

/** Lists the users for administrators, who say what they may do and delete them. */
export function AdminUsersPage() {
  const { data: users } = useSuspenseQuery(usersQuery);

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <PageHeader title="Users" />
      <DataTable
        columns={COLUMNS}
        data={users}
        searchLabel="Search users"
        emptyText="No users"
        getDrawerContent={({ original }) => <UserSummary user={original} />}
      />
    </main>
  );
}
