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

import { CalibrationSummary } from "@/components/calibration/calibration-summary";
import { CalibrationView } from "@/components/calibration/calibration-view";
import { useLastCalibration } from "@/components/calibration/use-last-calibration";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { Device } from "@/lib/api/devices";

/** Shows the calibration of a chip that is under way, or else the last one, if there was one. */
export function CalibrationCard({ device }: Props) {
  const recalibration = useLastCalibration(device.name);
  if (!recalibration) return null;

  return (
    <Card>
      <CardHeader className="flex-row flex-wrap items-center gap-3 space-y-0">
        <CardTitle>Calibration</CardTitle>
        <CalibrationSummary chip={device.name} recalibration={recalibration} />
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
