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
import { devicesQuery } from "@/lib/api/devices";
import { CHIP_COLUMNS } from "./chip-columns";
import { DashboardCard } from "./dashboard-card";

const MAX_SHOWN = 5;

/** Lists some chips, first those that take jobs. */
export function ChipsCard() {
  const { data: devices } = useSuspenseQuery(devicesQuery);
  const online = devices.filter(({ is_online }) => is_online);
  const others = devices.filter(({ is_online }) => !is_online);

  return (
    <DashboardCard title="Chips" to="/chips">
      <DataTable
        columns={CHIP_COLUMNS}
        data={[...online, ...others].slice(0, MAX_SHOWN)}
        emptyText="No chips"
        options={{ getRowId: ({ name }) => name }}
      />
    </DashboardCard>
  );
}
