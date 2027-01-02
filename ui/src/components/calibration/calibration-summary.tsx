// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { useQuery } from "@tanstack/react-query";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  getRecalibrationName,
  getRecalibrationStatus,
  getRecipesQuery,
  type Recalibration,
} from "@/lib/api/calibrations";
import { CancelButton } from "./cancel-button";

/** How a calibration that has started goes, its name and its age, with a button to cancel it. */
export function CalibrationSummary({ chip, recalibration }: Props) {
  const { data: recipes } = useQuery(getRecipesQuery(chip));
  const name = getRecalibrationName(recalibration, recipes);
  return (
    <>
      <StatusBadge status={getRecalibrationStatus(recalibration)} />
      <span className="text-sm text-muted-foreground">
        {name} · <RelativeTime time={recalibration.started_at!} isInText />
      </span>
      {recalibration.status === "started" && (
        <span className="ml-auto">
          <CancelButton
            recalibration={{ ...recalibration, name, device: chip }}
          />
        </span>
      )}
    </>
  );
}

interface Props {
  chip: string;
  recalibration: Recalibration;
}
