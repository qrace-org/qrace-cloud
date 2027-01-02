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

import { useQuery, useSuspenseInfiniteQuery } from "@tanstack/react-query";
import { useEffect } from "react";
import { useParams } from "react-router-dom";
import { CalibrationView } from "@/components/calibration/calibration-view";
import { Card, CardContent } from "@/components/ui/card";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { TwinBadge } from "@/components/ui/twin-badge";
import {
  getRecalibrationDuration,
  getRecalibrationName,
  getRecalibrationsQuery,
  getRecalibrationStatus,
  getRecipesQuery,
} from "@/lib/api/calibrations";
import { getDeviceQuery } from "@/lib/api/devices";
import { getLoadMore } from "@/lib/api/whole-list";
import { formatSeconds } from "@/lib/time";
import { NotFoundPage } from "./not-found";

/** Shows a calibration of a chip that is under way or over, with all its steps. */
export function AdminCalibrationPage() {
  const { name: device = "", id } = useParams();
  const recalibrations = useSuspenseInfiniteQuery(
    getRecalibrationsQuery(device),
  );
  const { data: recipes } = useQuery(getRecipesQuery(device));
  const { data: chip } = useQuery(getDeviceQuery(device));
  const recalibration = recalibrations.data.find((one) => one.id === id);

  // an old one is further down the list
  const loadMore = recalibration ? undefined : getLoadMore(recalibrations);
  useEffect(() => {
    loadMore?.();
  }, [loadMore]);

  if (!recalibration) {
    const isLast = !recalibrations.hasNextPage || recalibrations.isError;
    return isLast ? <NotFoundPage /> : null;
  }

  const { started_at, error } = recalibration;
  const duration = getRecalibrationDuration(recalibration);

  return (
    <main className="grid grid-cols-1 gap-6 p-4 sm:p-7">
      <header className="flex flex-wrap items-center gap-3">
        <h1 className="text-3xl font-semibold tracking-tight">
          <span className="block font-sans text-sm font-normal tracking-normal text-muted-foreground">
            Calibration
          </span>{" "}
          {getRecalibrationName(recalibration, recipes)}
        </h1>
        {chip?.twin_of && <TwinBadge />}
        <StatusBadge status={getRecalibrationStatus(recalibration)} />
        <span className="text-sm text-muted-foreground">
          {started_at && <RelativeTime time={started_at} />}
          {duration !== undefined && ` · ${formatSeconds(duration)}`}
        </span>
      </header>
      {error && (
        <p className="text-sm text-destructive [overflow-wrap:anywhere]">
          {error}
        </p>
      )}
      <Card>
        <CardContent className="pt-6">
          <CalibrationView device={device} recalibration={recalibration} />
        </CardContent>
      </Card>
    </main>
  );
}
