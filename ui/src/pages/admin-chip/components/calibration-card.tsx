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

import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { CalibrationView } from "@/components/calibration/calibration-view";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  getRecalibrationName,
  getRecalibrationsQuery,
  getRecalibrationStatus,
  getRecipesQuery,
} from "@/lib/api/calibrations";
import type { Device } from "@/lib/api/devices";
import { CancelButton } from "./cancel-button";

/** Shows the calibration of a chip that is under way, or else the last one, if there was one. */
export function CalibrationCard({ device }: Props) {
  const { data = [] } = useInfiniteQuery(getRecalibrationsQuery(device.name));
  const { data: recipes } = useQuery(getRecipesQuery(device.name));
  const recalibration =
    data.find(({ status }) => status === "started") ??
    data.find(({ started_at }) => started_at);
  if (!recalibration?.started_at) return null;
  const name = getRecalibrationName(recalibration, recipes);

  return (
    <Card>
      <CardHeader className="flex-row flex-wrap items-center gap-3 space-y-0">
        <CardTitle>Calibration</CardTitle>
        <StatusBadge status={getRecalibrationStatus(recalibration)} />
        <span className="text-sm text-muted-foreground">
          {name} · <RelativeTime time={recalibration.started_at} isInText />
        </span>
        {recalibration.status === "started" && (
          <span className="ml-auto">
            <CancelButton
              recalibration={{ ...recalibration, name, device: device.name }}
            />
          </span>
        )}
      </CardHeader>
      <CardContent>
        <CalibrationView
          // the step that was chosen is of the calibration before
          key={recalibration.id}
          device={device.name}
          recalibration={recalibration}
        />
      </CardContent>
    </Card>
  );
}

interface Props {
  device: Device;
}
