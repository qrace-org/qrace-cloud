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

import { CalibrationSummary } from "@/components/calibration/calibration-summary";
import { CalibrationView } from "@/components/calibration/calibration-view";
import { useLastCalibration } from "@/components/calibration/use-last-calibration";
import { ChipName } from "@/components/chip-name";

/** Shows an administrator the calibration of the chosen chip that is under way, or else the last one. */
export function CalibrationTab({ chip }: { chip: string }) {
  const recalibration = useLastCalibration(chip);
  if (!recalibration) {
    return <p className="text-sm text-muted-foreground">No calibrations</p>;
  }
  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="font-medium">
          <ChipName name={chip} />
        </h2>
        <CalibrationSummary chip={chip} recalibration={recalibration} />
      </div>
      <CalibrationView
        // the step that was chosen is of the calibration before
        key={recalibration.id}
        device={chip}
        recalibration={recalibration}
      />
    </div>
  );
}
