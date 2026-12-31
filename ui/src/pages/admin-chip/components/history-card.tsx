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

import { useQuery } from "@tanstack/react-query";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { DataTable } from "@/components/ui/data-table";
import { ErrorText } from "@/components/ui/error-text";
import {
  getRecalibrationsQuery,
  getRecipesQuery,
  isWaiting,
} from "@/lib/api/calibrations";
import type { Device } from "@/lib/api/devices";
import { CalibrationSummary } from "./calibration-summary";
import { HISTORY_COLUMNS } from "./history-columns";

/** Lists the calibrations of a chip that have begun or wait for its queue, the last first. */
export function HistoryCard({ device }: Props) {
  const { data = [], error } = useQuery(getRecalibrationsQuery(device.name));
  const { data: recipes } = useQuery(getRecipesQuery(device.name));
  const labels = new Map(recipes?.map(({ name, label }) => [name, label]));
  const rows = data
    .filter((one) => one.started_at || isWaiting(one))
    .map((recalibration) => ({
      ...recalibration,
      device: device.name,
      name: recalibration.recipe
        ? (labels.get(recalibration.recipe) ?? recalibration.recipe)
        : "Full",
    }));

  return (
    <Card>
      <CardHeader>
        <CardTitle>Calibration history</CardTitle>
      </CardHeader>
      <CardContent className="grid grid-cols-1 gap-4">
        <ErrorText error={error} />
        <DataTable
          columns={HISTORY_COLUMNS}
          data={rows}
          emptyText="No calibrations"
          getDrawerContent={({ original }) => (
            <CalibrationSummary recalibration={original} />
          )}
        />
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}
